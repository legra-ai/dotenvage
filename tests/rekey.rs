//! `dotenvage rekey`: migrate every encrypted value to a fresh
//! post-quantum key without ever losing the previous key.

#[path = "support/legacy_fixture.rs"]
mod legacy_fixture;

use std::fs;
use std::path::{
    Path,
    PathBuf,
};
use std::process::Command;

use assert_cmd::prelude::*;
use dotenvage::{
    AgeKeyKind,
    SecretManager,
};
use legacy_fixture::{
    LEGACY_ALPHA,
    LEGACY_BETA,
    LEGACY_GAMMA,
    LEGACY_IDENTITY,
};
use predicates::prelude::*;
use tempfile::TempDir;

const KEY_NAME: &str = "rekey-test/project";

/// An isolated project directory with its own key file and no access to
/// the user's real key stores.
struct Sandbox {
    dir: TempDir,
}

impl Sandbox {
    fn with_key(identity: &str) -> Self {
        let sandbox = Self {
            dir: TempDir::new().unwrap(),
        };
        let key_path = sandbox.key_path();
        fs::create_dir_all(key_path.parent().unwrap()).unwrap();
        fs::write(&key_path, identity).unwrap();
        sandbox
    }

    fn state_dir(&self) -> PathBuf {
        self.dir.path().join("state")
    }

    fn key_path(&self) -> PathBuf {
        self.state_dir().join(format!("{KEY_NAME}.key"))
    }

    fn backup_path(&self) -> PathBuf {
        self.state_dir().join(format!("{KEY_NAME}.key.legacy"))
    }

    fn project(&self) -> PathBuf {
        let project = self.dir.path().join("project");
        fs::create_dir_all(&project).unwrap();
        project
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let path = self.project().join(name);
        fs::write(&path, content).unwrap();
        path
    }

    fn rekey(&self) -> assert_cmd::assert::Assert {
        self.command().arg("rekey").assert()
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("dotenvage"));
        cmd.current_dir(self.project())
            .env_remove("DOTENVAGE_AGE_KEY")
            .env_remove("AGE_KEY")
            .env_remove("EKG_AGE_KEY")
            .env("HOME", self.dir.path())
            .env("XDG_STATE_HOME", self.state_dir())
            .env("AGE_KEY_NAME", KEY_NAME)
            .env("DOTENVAGE_KEYCHAIN_SERVICE", "dotenvage-rekey-test-absent")
            .env(
                "DOTENVAGE_SYSTEM_STORE_DIR",
                self.dir.path().join("system-store"),
            );
        cmd
    }

    fn current_key(&self) -> SecretManager {
        SecretManager::from_identity_string(&fs::read_to_string(self.key_path()).unwrap()).unwrap()
    }
}

fn value_of(path: &Path, name: &str) -> String {
    dotenvy::from_path_iter(path)
        .unwrap()
        .map(Result::unwrap)
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
        .unwrap()
}

#[test]
fn rekey_migrates_legacy_values_to_new_post_quantum_key() {
    let sandbox = Sandbox::with_key(LEGACY_IDENTITY);
    let env = sandbox.write(
        ".env",
        &format!(
            "# shared settings\nPLAIN_SETTING=keep-me\nALPHA_TOKEN={LEGACY_ALPHA}\nBETA_SECRET={LEGACY_BETA}\n"
        ),
    );
    let local = sandbox.write(".env.local", &format!("GAMMA_PASSWORD={LEGACY_GAMMA}\n"));

    sandbox
        .rekey()
        .success()
        .stdout(predicate::str::contains("legacy X25519"))
        .stdout(predicate::str::contains("Previous key backed up to"))
        .stdout(predicate::str::contains("New public recipient: age1pq1"))
        .stdout(predicate::str::contains("ALPHA_TOKEN"))
        .stdout(predicate::str::contains("BETA_SECRET"))
        .stdout(predicate::str::contains("GAMMA_PASSWORD"));

    let new_key = sandbox.current_key();
    assert_eq!(new_key.key_kind(), AgeKeyKind::PostQuantum);
    assert_eq!(
        fs::read_to_string(sandbox.backup_path()).unwrap(),
        LEGACY_IDENTITY
    );
    let old_key = SecretManager::from_identity_string(LEGACY_IDENTITY).unwrap();

    let env_content = fs::read_to_string(&env).unwrap();
    assert!(env_content.starts_with("# shared settings\nPLAIN_SETTING=keep-me\n"));
    for (path, name, plaintext) in [
        (&env, "ALPHA_TOKEN", "legacy-alpha"),
        (&env, "BETA_SECRET", "legacy beta with spaces"),
        (&local, "GAMMA_PASSWORD", "legacy-gamma"),
    ] {
        let value = value_of(path, name);
        assert!(
            SecretManager::is_encrypted(&value),
            "{name} stays encrypted"
        );
        assert_eq!(new_key.decrypt_value(&value).unwrap(), plaintext);
        assert!(
            old_key.decrypt_value(&value).is_err(),
            "{name} must not open with the old key"
        );
    }
    assert_eq!(value_of(&env, "PLAIN_SETTING"), "keep-me");
}

#[test]
fn rekey_writes_nothing_when_a_value_is_undecryptable() {
    let sandbox = Sandbox::with_key(LEGACY_IDENTITY);
    let foreign = SecretManager::generate()
        .unwrap()
        .encrypt_value("foreign")
        .unwrap();
    let env_content = format!("ALPHA_TOKEN={LEGACY_ALPHA}\n");
    let local_content = format!("GAMMA_PASSWORD={LEGACY_GAMMA}\nFOREIGN_SECRET={foreign}\n");
    let env = sandbox.write(".env", &env_content);
    let local = sandbox.write(".env.local", &local_content);

    sandbox
        .rekey()
        .failure()
        .stderr(predicate::str::contains("FOREIGN_SECRET"))
        .stderr(predicate::str::contains(".env.local"))
        .stderr(predicate::str::contains("nothing was written"));

    assert_eq!(fs::read_to_string(&env).unwrap(), env_content);
    assert_eq!(fs::read_to_string(&local).unwrap(), local_content);
    assert_eq!(
        fs::read_to_string(sandbox.key_path()).unwrap(),
        LEGACY_IDENTITY
    );
    assert!(!sandbox.backup_path().exists());
}

#[test]
fn rekey_rotates_a_post_quantum_key_and_keeps_previous_backups() {
    let first = SecretManager::generate().unwrap();
    let sandbox = Sandbox::with_key(&first.identity_string());
    fs::write(sandbox.backup_path(), "existing backup").unwrap();
    let env = sandbox.write(
        ".env",
        &format!("API_KEY={}\n", first.encrypt_value("rotate-me").unwrap()),
    );

    sandbox.rekey().success();

    let second = sandbox.current_key();
    assert_ne!(second.identity_string(), first.identity_string());
    assert_eq!(
        second.decrypt_value(&value_of(&env, "API_KEY")).unwrap(),
        "rotate-me"
    );
    assert_eq!(
        fs::read_to_string(sandbox.backup_path()).unwrap(),
        "existing backup"
    );
    let numbered = sandbox.state_dir().join(format!("{KEY_NAME}.key.legacy.1"));
    assert_eq!(
        fs::read_to_string(numbered).unwrap(),
        first.identity_string()
    );
}

#[test]
fn encrypting_with_a_legacy_key_tells_the_user_to_rekey() {
    let sandbox = Sandbox::with_key(LEGACY_IDENTITY);
    sandbox.write(".env.local", "API_TOKEN=plain\n");
    sandbox
        .command()
        .args(["encrypt", ".env.local"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("dotenvage rekey"));
}

#[test]
fn rekey_of_env_var_key_requires_a_new_key_file() {
    let sandbox = Sandbox::with_key(LEGACY_IDENTITY);
    fs::remove_file(sandbox.key_path()).unwrap();
    let env_content = format!("ALPHA_TOKEN={LEGACY_ALPHA}\n");
    let env = sandbox.write(".env", &env_content);

    sandbox
        .command()
        .env("DOTENVAGE_AGE_KEY", LEGACY_IDENTITY)
        .arg("rekey")
        .assert()
        .failure()
        .stderr(predicate::str::contains("--new-key-file"))
        .stderr(predicate::str::contains("nothing was written"));
    assert_eq!(fs::read_to_string(&env).unwrap(), env_content);

    let new_key_file = sandbox.dir.path().join("new.key");
    sandbox
        .command()
        .env("DOTENVAGE_AGE_KEY", LEGACY_IDENTITY)
        .arg("rekey")
        .arg("--new-key-file")
        .arg(&new_key_file)
        .assert()
        .success();
    let new_key =
        SecretManager::from_identity_string(&fs::read_to_string(&new_key_file).unwrap()).unwrap();
    assert_eq!(
        new_key
            .decrypt_value(&value_of(&env, "ALPHA_TOKEN"))
            .unwrap(),
        "legacy-alpha"
    );
    let backup = sandbox.dir.path().join("new.key.legacy");
    assert_eq!(fs::read_to_string(backup).unwrap(), LEGACY_IDENTITY);
}
