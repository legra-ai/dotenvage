//! Hybrid post-quantum keys and decrypt-only legacy X25519 keys.

#[path = "support/legacy_fixture.rs"]
mod legacy_fixture;

use dotenvage::{
    AgeKeyKind,
    SecretManager,
    SecretsError,
};
use legacy_fixture::{
    LEGACY_ALPHA,
    LEGACY_BETA,
    LEGACY_GAMMA,
    LEGACY_IDENTITY,
};

#[test]
fn generated_key_is_post_quantum_and_round_trips() {
    let manager = SecretManager::generate().unwrap();
    assert_eq!(manager.key_kind(), AgeKeyKind::PostQuantum);
    assert!(manager.identity_string().starts_with("AGE-SECRET-KEY-PQ-1"));
    assert!(manager.public_key_string().starts_with("age1pq1"));
    assert_eq!(
        manager.public_key().unwrap().to_string(),
        manager.public_key_string()
    );

    let encrypted = manager.encrypt_value("pq-secret").unwrap();
    let reloaded = SecretManager::from_identity_string(&manager.identity_string()).unwrap();
    assert_eq!(reloaded.decrypt_value(&encrypted).unwrap(), "pq-secret");
}

#[test]
fn other_post_quantum_key_cannot_decrypt() {
    let encrypted = SecretManager::generate()
        .unwrap()
        .encrypt_value("pq-secret")
        .unwrap();
    let other = SecretManager::generate().unwrap();
    assert!(matches!(
        other.decrypt_value(&encrypted),
        Err(SecretsError::DecryptionFailed(_))
    ));
}

#[test]
fn legacy_key_decrypts_values_from_older_releases() {
    let legacy = SecretManager::from_identity_string(LEGACY_IDENTITY).unwrap();
    assert_eq!(legacy.key_kind(), AgeKeyKind::LegacyX25519);
    assert_eq!(legacy.decrypt_value(LEGACY_ALPHA).unwrap(), "legacy-alpha");
    assert_eq!(
        legacy.decrypt_value(LEGACY_BETA).unwrap(),
        "legacy beta with spaces"
    );
    assert_eq!(legacy.decrypt_value(LEGACY_GAMMA).unwrap(), "legacy-gamma");
}

#[test]
fn legacy_key_refuses_to_encrypt_with_typed_error() {
    let legacy = SecretManager::from_identity_string(LEGACY_IDENTITY).unwrap();
    let error = legacy.encrypt_value("anything").unwrap_err();
    assert!(matches!(error, SecretsError::LegacyKeyCannotEncrypt));
    assert!(error.to_string().contains("dotenvage rekey"));
    assert!(matches!(
        legacy.public_key(),
        Err(SecretsError::LegacyKeyCannotEncrypt)
    ));
}

#[test]
fn post_quantum_key_cannot_decrypt_legacy_values() {
    let manager = SecretManager::generate().unwrap();
    assert!(manager.decrypt_value(LEGACY_ALPHA).is_err());
}

#[test]
fn unknown_identity_format_is_rejected() {
    assert!(matches!(
        SecretManager::from_identity_string("not-a-key"),
        Err(SecretsError::KeyLoadFailed(_))
    ));
}
