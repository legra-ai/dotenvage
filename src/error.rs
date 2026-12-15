//! Error types for dotenvage operations.

use thiserror::Error;

/// A specialized `Result` type for dotenvage operations.
pub type SecretsResult<T> = Result<T, SecretsError>;

/// Errors that can occur when working with encrypted secrets and environment
/// files.
#[derive(Debug, Error)]
pub enum SecretsError {
    /// Failed to load encryption key from file or environment variable.
    #[error("key load failed: {0}")]
    KeyLoadFailed(String),

    /// Failed to save encryption key to file.
    #[error("key save failed: {0}")]
    KeySaveFailed(String),

    /// Failed to encrypt a value.
    #[error("encryption failed: {0}")]
    EncryptionFailed(String),

    /// Failed to decrypt a value (e.g., wrong key, corrupted data).
    #[error("decryption failed: {0}")]
    DecryptionFailed(String),

    /// An encrypted value in an environment file could not be decrypted.
    /// Loading refuses the whole file set rather than dropping the value.
    #[error("cannot decrypt {variable} in {path}: {reason}")]
    UndecryptableValue {
        /// The file holding the value.
        path: String,
        /// The variable holding the value.
        variable: String,
        /// Why the value could not be decrypted.
        reason: DecryptFailure,
    },

    /// Failed to read an environment file.
    #[error("env file read failed for {path}: {reason}")]
    EnvFileReadFailed {
        /// The path to the file that couldn't be read.
        path: String,
        /// The reason for the failure.
        reason: String,
    },

    /// Failed to parse an environment file.
    #[error("env file parse failed for {path}: {reason}")]
    EnvFileParseFailed {
        /// The path to the file that couldn't be parsed.
        path: String,
        /// The reason for the failure.
        reason: String,
    },

    /// Environment variable not found in the process environment.
    #[error("env var not found: {key}")]
    EnvVarNotFound {
        /// The name of the variable that wasn't found.
        key: String,
    },

    /// Failed to write output.
    #[error("write failed: {0}")]
    WriteFailed(String),

    /// Key already exists and `force` was not set.
    #[error("key already exists: {0}")]
    KeyAlreadyExists(String),

    /// Required elevated privileges (sudo/admin).
    #[error("insufficient privileges: {0}")]
    InsufficientPrivileges(String),

    /// The loaded key is a legacy X25519 identity, which can only
    /// decrypt. New values are always encrypted to a hybrid post-quantum
    /// recipient.
    #[error(
        "encryption refused: the loaded key is a legacy X25519 key (decrypt-only); \
         run `dotenvage rekey` to migrate to a post-quantum key"
    )]
    LegacyKeyCannotEncrypt,

    /// `rekey` found an encrypted value that the current key cannot
    /// decrypt. Nothing was written.
    #[error("rekey refused: cannot decrypt {variable} in {path}: {reason} (nothing was written)")]
    RekeyUndecryptableValue {
        /// The file containing the value.
        path: String,
        /// The variable holding the value.
        variable: String,
        /// The reason decryption failed.
        reason: String,
    },

    /// `rekey` cannot persist the new key where the current key came
    /// from. Nothing was written.
    #[error("rekey refused: {0} (nothing was written)")]
    RekeyKeyStoreUnsupported(String),
}

/// Why an encrypted value could not be decrypted.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DecryptFailure {
    /// The value was encrypted to recipients the loaded key is not
    /// among.
    #[error(
        "no matching identity: the value was encrypted to a recipient \
         the loaded age key does not hold"
    )]
    NoMatchingIdentity,
    /// The value is not well-formed age ciphertext (bad base64, header,
    /// or payload).
    #[error("invalid ciphertext: {0}")]
    InvalidCiphertext(String),
    /// The plaintext is not valid UTF-8.
    #[error("plaintext is not valid UTF-8: {0}")]
    NotUtf8(String),
}

impl DecryptFailure {
    /// Classifies an age decryption error.
    pub(crate) fn from_age(err: &age::DecryptError) -> Self {
        match err {
            age::DecryptError::NoMatchingKeys => Self::NoMatchingIdentity,
            other => Self::InvalidCiphertext(other.to_string()),
        }
    }

    /// Wraps this failure with the file and variable it concerns.
    pub fn in_file(self, path: impl Into<String>, variable: impl Into<String>) -> SecretsError {
        SecretsError::UndecryptableValue {
            path: path.into(),
            variable: variable.into(),
            reason: self,
        }
    }
}

impl From<DecryptFailure> for SecretsError {
    fn from(failure: DecryptFailure) -> Self {
        Self::DecryptionFailed(failure.to_string())
    }
}
