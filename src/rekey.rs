//! Safe key rotation: migrate every encrypted value to a fresh hybrid
//! post-quantum key.
//!
//! The migration is planned entirely in memory first. Nothing is written
//! unless every encrypted value in every targeted file decrypts with the
//! current key and re-encrypts to (and verifies against) the new key. The
//! previous key is then backed up next to its store before the new key
//! replaces it, and only after that are the `.env` files rewritten.

use std::io::Write as _;
use std::path::{
    Path,
    PathBuf,
};

use age::secrecy::ExposeSecret;

use crate::error::{
    SecretsError,
    SecretsResult,
};
use crate::key::AgeKeyKind;
use crate::key_source::KeySource;
use crate::manager::{
    KeyLocation,
    SecretManager,
};

/// Options for [`SecretManager::rekey`].
#[derive(Debug, Clone, Default)]
pub struct RekeyOptions {
    /// The `.env*` files to migrate. Empty means every `.env` / `.env.*`
    /// file in the current directory (see
    /// [`EnvLoader::discover_env_files`](crate::EnvLoader::discover_env_files)).
    pub files: Vec<PathBuf>,
    /// Additionally write the new key to this file. Required when the
    /// current key is only available from an environment variable.
    pub new_key_file: Option<PathBuf>,
}

/// One encrypted variable migrated by a rekey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RekeyedVariable {
    name: String,
}

impl RekeyedVariable {
    /// The variable name.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// One file whose encrypted values a rekey re-encrypted.
#[derive(Debug, Clone)]
pub struct RekeyedFile {
    path: PathBuf,
    variables: Vec<RekeyedVariable>,
    rewritten: String,
}

impl RekeyedFile {
    /// The file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The re-encrypted variables, in file order.
    pub fn variables(&self) -> &[RekeyedVariable] {
        &self.variables
    }

    /// Plans the migration of one file: every `ENC[AGE:...]` (or armored)
    /// value is decrypted with `old` and re-encrypted to `new`, in place,
    /// leaving all other bytes untouched.
    fn plan(path: &Path, old: &SecretManager, new: &SecretManager) -> SecretsResult<Self> {
        let content =
            std::fs::read_to_string(path).map_err(|e| SecretsError::EnvFileReadFailed {
                path: path.display().to_string(),
                reason: e.to_string(),
            })?;
        let mut rewritten = String::with_capacity(content.len());
        let mut cursor = 0usize;
        // bounded: one entry per encrypted variable of a single .env file
        let mut variables = Vec::new();
        for item in dotenvy::from_read_iter(content.as_bytes()) {
            let (name, value) = item.map_err(|e| SecretsError::EnvFileParseFailed {
                path: path.display().to_string(),
                reason: e.to_string(),
            })?;
            if !SecretManager::is_encrypted(&value) {
                continue;
            }
            let undecryptable = |reason: String| SecretsError::RekeyUndecryptableValue {
                path: path.display().to_string(),
                variable: name.clone(),
                reason,
            };
            let plaintext = old
                .decrypt_value(&value)
                .map_err(|e| undecryptable(e.to_string()))?;
            let token = value.trim();
            let offset = content[cursor..].find(token).ok_or_else(|| {
                undecryptable("encrypted value not found verbatim in the file".to_string())
            })?;
            let reencrypted = new.encrypt_value(&plaintext)?;
            Self::verify(&reencrypted, &plaintext, old, new)
                .map_err(|e| undecryptable(e.to_string()))?;
            rewritten.push_str(&content[cursor..cursor + offset]);
            rewritten.push_str(&reencrypted);
            cursor += offset + token.len();
            variables.push(RekeyedVariable { name });
        }
        rewritten.push_str(&content[cursor..]);
        Ok(Self {
            path: path.to_path_buf(),
            variables,
            rewritten,
        })
    }

    /// Confirms that `reencrypted` opens with `new` to `plaintext` and no
    /// longer opens with `old`.
    fn verify(
        reencrypted: &str,
        plaintext: &str,
        old: &SecretManager,
        new: &SecretManager,
    ) -> SecretsResult<()> {
        if new.decrypt_value(reencrypted)? != plaintext {
            return Err(SecretsError::EncryptionFailed(
                "re-encrypted value does not round-trip with the new key".to_string(),
            ));
        }
        if old.decrypt_value(reencrypted).is_ok() {
            return Err(SecretsError::EncryptionFailed(
                "re-encrypted value still opens with the previous key".to_string(),
            ));
        }
        Ok(())
    }

    /// Atomically replaces the file contents, keeping its permissions.
    fn write(&self) -> SecretsResult<()> {
        let fail = |what: &str, e: std::io::Error| {
            SecretsError::WriteFailed(format!("{what} {}: {e}", self.path.display()))
        };
        let dir = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let permissions = std::fs::metadata(&self.path)
            .map_err(|e| fail("metadata", e))?
            .permissions();
        let mut temp =
            tempfile::NamedTempFile::new_in(dir).map_err(|e| fail("temp file for", e))?;
        temp.write_all(self.rewritten.as_bytes())
            .map_err(|e| fail("write", e))?;
        temp.as_file().sync_all().map_err(|e| fail("sync", e))?;
        std::fs::set_permissions(temp.path(), permissions).map_err(|e| fail("chmod", e))?;
        temp.persist(&self.path)
            .map_err(|e| fail("replace", e.error))?;
        Ok(())
    }
}

/// The in-memory migration of a set of files. Building it writes nothing.
#[derive(Debug, Clone)]
pub struct RekeyPlan {
    files: Vec<RekeyedFile>,
}

impl RekeyPlan {
    /// Plans the migration of `files` from `old` to `new`.
    ///
    /// # Errors
    ///
    /// Returns [`SecretsError::LegacyKeyCannotEncrypt`] when `new` is a
    /// legacy key, and [`SecretsError::RekeyUndecryptableValue`] naming the
    /// file and variable when any encrypted value cannot be decrypted with
    /// `old`.
    pub fn new(old: &SecretManager, new: &SecretManager, files: &[PathBuf]) -> SecretsResult<Self> {
        new.public_key()?;
        let files = files
            .iter()
            .map(|path| RekeyedFile::plan(path, old, new))
            .collect::<SecretsResult<Vec<_>>>()?;
        Ok(Self { files })
    }

    /// The planned files that contain at least one encrypted value.
    pub fn changed_files(&self) -> impl Iterator<Item = &RekeyedFile> {
        self.files.iter().filter(|f| !f.variables.is_empty())
    }

    /// Writes every changed file.
    ///
    /// # Errors
    ///
    /// Returns [`SecretsError::WriteFailed`] naming the files already
    /// rewritten when a write fails.
    pub fn write(&self) -> SecretsResult<()> {
        // bounded: one entry per targeted file
        let mut written = Vec::new();
        for file in self.changed_files() {
            file.write().map_err(|e| {
                SecretsError::WriteFailed(format!(
                    "{e}; files already rewritten: [{}]",
                    written.join(", ")
                ))
            })?;
            written.push(file.path.display().to_string());
        }
        Ok(())
    }
}

/// What [`SecretManager::rekey`] changed.
#[derive(Debug, Clone)]
pub struct RekeyReport {
    /// The kind of the replaced key.
    pub previous_kind: AgeKeyKind,
    /// Where the replaced key was loaded from.
    pub previous_source: KeySource,
    /// Backup of the replaced key.
    pub backup_path: PathBuf,
    /// Recipient of the new key (`age1pq1...`).
    pub new_public_key: String,
    /// Stores now holding the new key.
    pub key_locations: Vec<KeyLocation>,
    /// Files whose values were re-encrypted.
    pub files: Vec<RekeyedFile>,
}

impl SecretManager {
    /// Rotates the current key (legacy X25519 or post-quantum) to a fresh
    /// hybrid post-quantum key and re-encrypts every encrypted value in the
    /// targeted `.env*` files.
    ///
    /// Steps, each only after the previous one fully succeeded:
    ///
    /// 1. Load the current key and generate a new post-quantum key.
    /// 2. Decrypt and re-encrypt every value in memory, verifying each against
    ///    both keys. Any failure aborts with nothing written.
    /// 3. Back up the current key to `<store path>.legacy` (never overwriting
    ///    an existing backup).
    /// 4. Replace the key in every store that held it (the store it was loaded
    ///    from plus any other key store holding the same key), and in
    ///    [`RekeyOptions::new_key_file`] if given.
    /// 5. Atomically rewrite the changed `.env*` files.
    ///
    /// # Errors
    ///
    /// Returns [`SecretsError::RekeyUndecryptableValue`] when a value
    /// cannot be decrypted, [`SecretsError::RekeyKeyStoreUnsupported`] when
    /// the new key would have nowhere to be stored, or a store/file error.
    pub fn rekey(options: RekeyOptions) -> SecretsResult<RekeyReport> {
        let (old, source) = Self::load_key_with_source()?;
        let files = if options.files.is_empty() {
            crate::EnvLoader::discover_env_files(Path::new("."))?
        } else {
            options.files.clone()
        };
        let new = Self::generate()?;
        let plan = RekeyPlan::new(&old, &new, &files)?;

        let mut targets = Self::stores_holding(&old, &source)?;
        let backup_base = targets
            .iter()
            .find_map(Self::backup_base_path_for)
            .or_else(|| options.new_key_file.clone());
        if let Some(path) = &options.new_key_file {
            let target = KeySource::File(path.clone());
            if let Some(data) = Self::read_identity_from(&target)?
                && !old.key().matches_serialized(&data)
            {
                return Err(SecretsError::KeyAlreadyExists(format!(
                    "{} holds a different key (nothing was written)",
                    path.display()
                )));
            }
            if !targets.contains(&target) {
                targets.push(target);
            }
        }
        let Some(backup_base) = backup_base else {
            return Err(SecretsError::RekeyKeyStoreUnsupported(format!(
                "the current key comes from {source} and no key store holds it; \
                 pass --new-key-file (RekeyOptions::new_key_file) to receive the new key"
            )));
        };

        let backup_path = old.back_up_to(&backup_base)?;
        let key_locations = new.replace_in_stores(&targets).map_err(|e| {
            SecretsError::KeySaveFailed(Self::after_backup(
                &e,
                &backup_path,
                "no .env file was modified",
            ))
        })?;
        plan.write().map_err(|e| {
            SecretsError::WriteFailed(Self::after_backup(
                &e,
                &backup_path,
                "the new key is already stored",
            ))
        })?;

        Ok(RekeyReport {
            previous_kind: old.key_kind(),
            previous_source: source,
            backup_path,
            new_public_key: new.public_key_string(),
            key_locations,
            files: plan.changed_files().cloned().collect(),
        })
    }

    /// The persistent stores holding `old`'s key: `source` itself (if
    /// persistent) plus every other store with the same identity.
    fn stores_holding(old: &SecretManager, source: &KeySource) -> SecretsResult<Vec<KeySource>> {
        // bounded: at most the three persistent key stores
        let mut targets = Vec::new();
        if source.is_persistent() {
            targets.push(source.clone());
        }
        for candidate in Self::persistent_key_sources() {
            if targets.contains(&candidate) {
                continue;
            }
            if let Some(data) = Self::read_identity_from(&candidate)?
                && old.key().matches_serialized(&data)
            {
                targets.push(candidate);
            }
        }
        Ok(targets)
    }

    /// Writes this key to every target and checks it reads back.
    fn replace_in_stores(&self, targets: &[KeySource]) -> SecretsResult<Vec<KeyLocation>> {
        // bounded: at most four key stores
        let mut locations = Vec::new();
        for target in targets {
            let location = self.write_identity_to(target)?;
            let stored = Self::read_identity_from(target)?;
            if !stored.is_some_and(|data| self.key().matches_serialized(&data)) {
                return Err(SecretsError::KeySaveFailed(format!(
                    "{target} does not hold the new key after writing it"
                )));
            }
            locations.push(location);
        }
        Ok(locations)
    }

    /// Writes this key to `<base>.legacy` (or `<base>.legacy.N` when that
    /// exists), never overwriting, with owner-only permissions.
    fn back_up_to(&self, base: &Path) -> SecretsResult<PathBuf> {
        let identity = self.key().to_secret_string();
        for attempt in 0u32..1000 {
            let suffix = match attempt {
                0 => ".legacy".to_string(),
                index => format!(".legacy.{index}"),
            };
            let mut name = base.as_os_str().to_owned();
            name.push(&suffix);
            let path = PathBuf::from(name);
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent).map_err(|e| {
                    SecretsError::KeySaveFailed(format!("create dir {}: {e}", parent.display()))
                })?;
            }
            let mut open = std::fs::OpenOptions::new();
            open.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                open.mode(0o600);
            }
            let mut file = match open.open(&path) {
                Ok(file) => file,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => {
                    return Err(SecretsError::KeySaveFailed(format!(
                        "back up previous key to {}: {e}",
                        path.display()
                    )));
                }
            };
            file.write_all(identity.expose_secret().as_bytes())
                .and_then(|()| file.sync_all())
                .map_err(|e| {
                    SecretsError::KeySaveFailed(format!(
                        "back up previous key to {}: {e}",
                        path.display()
                    ))
                })?;
            return Ok(path);
        }
        Err(SecretsError::KeySaveFailed(format!(
            "no free backup name next to {}",
            base.display()
        )))
    }

    fn after_backup(error: &SecretsError, backup: &Path, state: &str) -> String {
        format!(
            "{error}; {state}; the previous key is backed up at {}",
            backup.display()
        )
    }
}
