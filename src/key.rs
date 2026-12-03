//! Typed age identities understood by dotenvage.
//!
//! New keys are always hybrid post-quantum identities (ML-KEM-768 +
//! X25519 via HPKE, age's native `pq` recipient type). Identities
//! serialize as `AGE-SECRET-KEY-PQ-1...` and their recipients as
//! `age1pq1...`.
//!
//! Legacy X25519 identities (`AGE-SECRET-KEY-1...`) are still accepted
//! so that existing values can be decrypted and migrated with
//! `dotenvage rekey`, but they can never encrypt.

use std::fmt;
use std::str::FromStr;

use age::secrecy::{
    ExposeSecret,
    SecretString,
};
use age::{
    pq,
    x25519,
};

use crate::error::{
    SecretsError,
    SecretsResult,
};

/// The kind of an [`AgeKey`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AgeKeyKind {
    /// Hybrid post-quantum identity (ML-KEM-768 + X25519).
    PostQuantum,
    /// Legacy X25519 identity: decrypt-only.
    LegacyX25519,
}

impl AgeKeyKind {
    /// Returns `true` when keys of this kind may encrypt new values.
    pub fn can_encrypt(self) -> bool {
        matches!(self, Self::PostQuantum)
    }
}

impl fmt::Display for AgeKeyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PostQuantum => f.write_str("post-quantum (ML-KEM-768 + X25519)"),
            Self::LegacyX25519 => f.write_str("legacy X25519 (decrypt-only)"),
        }
    }
}

/// An age identity loaded by dotenvage.
#[derive(Clone)]
pub enum AgeKey {
    /// Hybrid post-quantum identity, used for all new keys.
    PostQuantum(pq::Identity),
    /// Legacy X25519 identity, accepted for decryption and migration only.
    LegacyX25519(x25519::Identity),
}

impl AgeKey {
    /// Prefix of a serialized hybrid post-quantum identity.
    pub const POST_QUANTUM_PREFIX: &'static str = "AGE-SECRET-KEY-PQ-1";
    /// Prefix of a serialized legacy X25519 identity.
    pub const LEGACY_X25519_PREFIX: &'static str = "AGE-SECRET-KEY-1";

    /// Generates a fresh hybrid post-quantum identity.
    pub fn generate() -> Self {
        Self::PostQuantum(pq::Identity::generate())
    }

    /// Returns the kind of this key.
    pub fn kind(&self) -> AgeKeyKind {
        match self {
            Self::PostQuantum(_) => AgeKeyKind::PostQuantum,
            Self::LegacyX25519(_) => AgeKeyKind::LegacyX25519,
        }
    }

    /// Returns the post-quantum recipient used to encrypt new values.
    ///
    /// # Errors
    ///
    /// Returns [`SecretsError::LegacyKeyCannotEncrypt`] for a legacy
    /// X25519 key.
    pub fn encryption_recipient(&self) -> SecretsResult<pq::Recipient> {
        match self {
            Self::PostQuantum(identity) => Ok(identity.to_public()),
            Self::LegacyX25519(_) => Err(SecretsError::LegacyKeyCannotEncrypt),
        }
    }

    /// Returns the recipient string (`age1pq1...` or legacy `age1...`).
    pub fn recipient_string(&self) -> String {
        match self {
            Self::PostQuantum(identity) => identity.to_public().to_string(),
            Self::LegacyX25519(identity) => identity.to_public().to_string(),
        }
    }

    /// Returns this key as an age decryption identity.
    pub fn as_identity(&self) -> &dyn age::Identity {
        match self {
            Self::PostQuantum(identity) => identity,
            Self::LegacyX25519(identity) => identity,
        }
    }

    /// Serializes the private identity.
    pub fn to_secret_string(&self) -> SecretString {
        match self {
            Self::PostQuantum(identity) => identity.to_string(),
            Self::LegacyX25519(identity) => identity.to_string(),
        }
    }

    /// Returns `true` when `data` holds the same private identity.
    pub fn matches_serialized(&self, data: &str) -> bool {
        data.trim() == self.to_secret_string().expose_secret()
    }
}

impl FromStr for AgeKey {
    type Err = SecretsError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        if trimmed
            .to_ascii_uppercase()
            .starts_with(Self::POST_QUANTUM_PREFIX)
        {
            return trimmed
                .parse::<pq::Identity>()
                .map(Self::PostQuantum)
                .map_err(|e| SecretsError::KeyLoadFailed(format!("parse post-quantum key: {e}")));
        }
        if trimmed
            .to_ascii_uppercase()
            .starts_with(Self::LEGACY_X25519_PREFIX)
        {
            return trimmed
                .parse::<x25519::Identity>()
                .map(Self::LegacyX25519)
                .map_err(|e| SecretsError::KeyLoadFailed(format!("parse legacy X25519 key: {e}")));
        }
        Err(SecretsError::KeyLoadFailed(format!(
            "parse key: expected an identity starting with '{}' or '{}'",
            Self::POST_QUANTUM_PREFIX,
            Self::LEGACY_X25519_PREFIX
        )))
    }
}

impl From<pq::Identity> for AgeKey {
    fn from(identity: pq::Identity) -> Self {
        Self::PostQuantum(identity)
    }
}

impl From<x25519::Identity> for AgeKey {
    fn from(identity: x25519::Identity) -> Self {
        Self::LegacyX25519(identity)
    }
}

impl fmt::Debug for AgeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AgeKey")
            .field("kind", &self.kind())
            .field("recipient", &self.recipient_string())
            .finish_non_exhaustive()
    }
}
