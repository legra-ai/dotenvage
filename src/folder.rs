//! Reading chosen variables of a folder without side effects.

use std::collections::{
    BTreeMap,
    HashMap,
    HashSet,
};
use std::fmt;
use std::path::{
    Path,
    PathBuf,
};

use crate::error::{
    SecretsError,
    SecretsResult,
};
use crate::loader::EnvLoader;
use crate::manager::SecretManager;
use crate::scope::EnvScope;

/// The `.env` files of one folder, read for chosen variables only.
///
/// [`EnvLoader`] is for a program that owns its configuration: it needs a
/// key up front, and one value it cannot decrypt fails the whole load.
/// `EnvFolder` is for a program that looks for its own few variables in a
/// folder that belongs to somebody else:
///
/// - files are layered as [`EnvLoader::load_from_dir`] layers them, including
///   files selected by a setting such as `NODE_ENV` in an earlier one;
/// - the process environment is read for those settings and never changed;
/// - a key is looked for only when a chosen value is encrypted, using the key
///   name the folder's own `.env.local` or `.env` gives;
/// - values nobody chose are neither decoded nor decrypted.
///
/// Only the given folder is read, never the ones above it. An encrypted
/// layering setting is ignored, since no key is available at that point.
///
/// # Examples
///
/// ```rust
/// use dotenvage::EnvFolder;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # let project = tempfile::tempdir()?;
/// # std::fs::write(project.path().join(".env"), "MYAPP_REGION=eu\nOTHER=1\n")?;
/// let variables = EnvFolder::new(project.path()).variables(|name| name.starts_with("MYAPP_"))?;
/// for variable in &variables {
///     match variable.value() {
///         Ok(value) => println!("{} has {} characters", variable.name(), value.len()),
///         Err(error) => eprintln!("{}: {error}", variable.path().display()),
///     }
/// }
/// # assert_eq!(variables.len(), 1);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct EnvFolder {
    path: PathBuf,
}

impl EnvFolder {
    /// Names the folder to read. Nothing is read yet.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Reads the variables whose name `wanted` accepts, sorted by name.
    ///
    /// Each variable holds the value of the most specific file that sets
    /// it. A value that cannot be decoded or decrypted is returned as that
    /// variable's own error, beside the readable ones.
    ///
    /// # Errors
    ///
    /// Returns an error if a `.env` file that applies cannot be read, or if
    /// a layering setting in it is malformed.
    pub fn variables(&self, wanted: impl Fn(&str) -> bool) -> SecretsResult<Vec<FolderVariable>> {
        let chosen = self.layered(wanted)?;
        let needs_key = chosen.values().any(FolderVariable::is_encrypted);
        let key = needs_key.then(|| SecretManager::load_key_for(&self.path));
        Ok(chosen
            .into_values()
            .map(|variable| match &key {
                Some(key) => variable.decrypted(key),
                None => variable,
            })
            .collect())
    }

    /// The chosen variables as written, still encrypted.
    fn layered(
        &self,
        wanted: impl Fn(&str) -> bool,
    ) -> SecretsResult<BTreeMap<String, FolderVariable>> {
        let mut scope = EnvScope::default();
        // bounded: the .env files of one folder, and the chosen names in them
        let mut read = HashSet::new();
        let mut chosen = BTreeMap::new();
        while let Some(path) = EnvLoader::env_paths_in(&self.path, &scope)
            .into_iter()
            .find(|path| !read.contains(path) && !path.is_dir())
        {
            let content =
                std::fs::read_to_string(&path).map_err(|e| SecretsError::EnvFileReadFailed {
                    path: path.display().to_string(),
                    reason: e.to_string(),
                })?;
            let mut settings = HashMap::new();
            for (name, raw) in EnvLoader::raw_env_file_values(&content) {
                if EnvLoader::DIMENSION_VARS.contains(&name) {
                    settings.insert(
                        name.to_owned(),
                        EnvLoader::decode_env_file_value(raw, &path)?,
                    );
                }
                if wanted(name) {
                    let value = EnvLoader::decode_env_file_value(raw, &path);
                    chosen.insert(name.to_owned(), FolderVariable::new(name, &path, value));
                }
            }
            for (name, value) in EnvLoader::discover_dimensions_in(&settings, &scope) {
                scope.set(name, value);
            }
            read.insert(path);
        }
        Ok(chosen)
    }
}

/// One variable found by [`EnvFolder::variables`].
///
/// Its `Debug` form leaves the value out.
pub struct FolderVariable {
    name: String,
    path: PathBuf,
    value: SecretsResult<String>,
}

impl FolderVariable {
    fn new(name: &str, path: &Path, value: SecretsResult<String>) -> Self {
        Self {
            name: name.to_owned(),
            path: path.to_owned(),
            value,
        }
    }

    /// The variable's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The file that sets the variable.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The decrypted value.
    ///
    /// # Errors
    ///
    /// Returns [`SecretsError::KeyLoadFailed`] when no usable key was found,
    /// [`SecretsError::UndecryptableValue`] when the key does not fit the
    /// value, and [`SecretsError::EnvFileParseFailed`] when the value is
    /// malformed. None of these messages contains the value.
    pub fn value(&self) -> Result<&str, &SecretsError> {
        self.value.as_deref()
    }

    fn is_encrypted(&self) -> bool {
        self.value.as_deref().is_ok_and(SecretManager::is_encrypted)
    }

    fn decrypted(mut self, key: &SecretsResult<SecretManager>) -> Self {
        if !self.is_encrypted() {
            return self;
        }
        self.value = self.value.and_then(|value| match key {
            Ok(key) => key.try_decrypt_value(&value).map_err(|failure| {
                failure.in_file(self.path.display().to_string(), self.name.as_str())
            }),
            Err(SecretsError::KeyLoadFailed(reason)) => {
                Err(SecretsError::KeyLoadFailed(reason.clone()))
            }
            Err(other) => Err(SecretsError::KeyLoadFailed(other.to_string())),
        });
        self
    }
}

impl fmt::Debug for FolderVariable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FolderVariable")
            .field("name", &self.name)
            .field("path", &self.path)
            .field("readable", &self.value.is_ok())
            .finish_non_exhaustive()
    }
}
