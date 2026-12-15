//! A value that cannot be decrypted is a hard, typed error that names
//! the variable, the file, and the reason. It is never dropped with a
//! stderr warning, and `dotenvage get` never reports it as "not found".

use std::fs;
use std::process::Command;

use assert_cmd::prelude::*;
use dotenvage::{
    DecryptFailure,
    EnvLoader,
    SecretManager,
    SecretsError,
};
use predicates::prelude::*;
use tempfile::TempDir;

/// Writes `.env` holding one value of ours, one value encrypted to a
/// stranger's key, and one plain value.
fn project_with_foreign_value(mine: &SecretManager) -> TempDir {
    let dir = TempDir::new().unwrap();
    let stranger = SecretManager::generate().unwrap();
    let contents = format!(
        "MINE={}\nFOREIGN_TOKEN={}\nPLAIN_VALUE=hello\n",
        mine.encrypt_value("mine-secret").unwrap(),
        stranger.encrypt_value("stranger-secret").unwrap(),
    );
    fs::write(dir.path().join(".env"), contents).unwrap();
    dir
}

fn assert_no_matching_identity(err: &SecretsError, path_suffix: &str) {
    match err {
        SecretsError::UndecryptableValue {
            path,
            variable,
            reason,
        } => {
            assert_eq!(variable, "FOREIGN_TOKEN");
            assert!(path.ends_with(path_suffix), "path was {path}");
            assert_eq!(reason, &DecryptFailure::NoMatchingIdentity);
        }
        other => panic!("expected UndecryptableValue, got {other:?}"),
    }
    let message = err.to_string();
    assert!(message.contains("FOREIGN_TOKEN"), "{message}");
    assert!(message.contains(".env"), "{message}");
    assert!(message.contains("no matching identity"), "{message}");
}

#[test]
fn load_env_file_refuses_a_value_encrypted_to_another_key() {
    let mine = SecretManager::generate().unwrap();
    let dir = project_with_foreign_value(&mine);
    let loader = EnvLoader::with_manager(mine);

    let err = loader
        .load_env_file(&dir.path().join(".env"))
        .expect_err("an undecryptable value must fail the load");

    assert_no_matching_identity(&err, ".env");
}

#[test]
fn load_from_dir_refuses_and_leaves_the_process_environment_untouched() {
    let mine = SecretManager::generate().unwrap();
    let dir = project_with_foreign_value(&mine);
    let loader = EnvLoader::with_manager(mine);

    let err = loader
        .load_from_dir(dir.path())
        .expect_err("an undecryptable value must fail the load");

    assert_no_matching_identity(&err, ".env");
    assert!(
        std::env::var("MINE").is_err(),
        "a failed load must not set any variable"
    );
}

#[test]
fn corrupt_ciphertext_is_reported_as_invalid_ciphertext() {
    let mine = SecretManager::generate().unwrap();
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join(".env"), "BROKEN=ENC[AGE:b64:not-base64!]\n").unwrap();
    let loader = EnvLoader::with_manager(mine);

    let err = loader
        .load_env_file(&dir.path().join(".env"))
        .expect_err("corrupt ciphertext must fail the load");

    match err {
        SecretsError::UndecryptableValue {
            variable, reason, ..
        } => {
            assert_eq!(variable, "BROKEN");
            assert!(
                matches!(reason, DecryptFailure::InvalidCiphertext(_)),
                "reason was {reason:?}"
            );
        }
        other => panic!("expected UndecryptableValue, got {other:?}"),
    }
}

#[test]
fn cli_get_says_the_value_cannot_be_decrypted_not_that_it_is_missing() {
    let mine = SecretManager::generate().unwrap();
    let dir = project_with_foreign_value(&mine);

    Command::new(assert_cmd::cargo::cargo_bin!("dotenvage"))
        .current_dir(dir.path())
        .env_remove("AGE_KEY")
        .env_remove("EKG_AGE_KEY")
        .env_remove("AGE_KEY_NAME")
        .env_remove("EKG_AGE_KEY_NAME")
        .env("DOTENVAGE_AGE_KEY", mine.identity_string())
        .args(["get", "FOREIGN_TOKEN"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("cannot decrypt FOREIGN_TOKEN"))
        .stderr(predicate::str::contains("no matching identity"))
        .stderr(predicate::str::contains("not found").not())
        .stderr(predicate::str::contains("skipping").not());
}

#[test]
fn cli_get_with_file_names_the_variable_and_file() {
    let mine = SecretManager::generate().unwrap();
    let dir = project_with_foreign_value(&mine);

    Command::new(assert_cmd::cargo::cargo_bin!("dotenvage"))
        .current_dir(dir.path())
        .env_remove("AGE_KEY")
        .env_remove("EKG_AGE_KEY")
        .env_remove("AGE_KEY_NAME")
        .env_remove("EKG_AGE_KEY_NAME")
        .env("DOTENVAGE_AGE_KEY", mine.identity_string())
        .args(["get", "FOREIGN_TOKEN", "--file", ".env"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "cannot decrypt FOREIGN_TOKEN in .env",
        ))
        .stderr(predicate::str::contains("no matching identity"));
}

#[test]
fn cli_get_still_returns_a_value_of_ours() {
    let mine = SecretManager::generate().unwrap();
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join(".env"),
        format!("MINE={}\n", mine.encrypt_value("mine-secret").unwrap()),
    )
    .unwrap();

    Command::new(assert_cmd::cargo::cargo_bin!("dotenvage"))
        .current_dir(dir.path())
        .env_remove("AGE_KEY")
        .env_remove("EKG_AGE_KEY")
        .env_remove("AGE_KEY_NAME")
        .env_remove("EKG_AGE_KEY_NAME")
        .env("DOTENVAGE_AGE_KEY", mine.identity_string())
        .args(["get", "MINE"])
        .assert()
        .success()
        .stdout("mine-secret\n");
}
