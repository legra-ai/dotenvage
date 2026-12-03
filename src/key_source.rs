//! Where a loaded key came from.

use std::fmt;
use std::path::PathBuf;

/// The store a key was loaded from by
/// [`SecretManager::load_key_with_source`](crate::SecretManager::load_key_with_source).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySource {
    /// An environment variable holding the full identity string.
    EnvVar(&'static str),
    /// The user-level OS keychain.
    OsKeychain {
        /// Keychain service name.
        service: String,
        /// Keychain account name (the key name).
        account: String,
    },
    /// The system-level store (macOS System Keychain or a protected
    /// file).
    SystemStore {
        /// The key name.
        key_name: String,
    },
    /// A key file on disk.
    File(PathBuf),
}

impl KeySource {
    /// Environment variables consulted for a key, in priority order.
    pub const ENV_VARS: [&'static str; 3] = ["DOTENVAGE_AGE_KEY", "AGE_KEY", "EKG_AGE_KEY"];

    /// Returns `true` for stores that can be written back to.
    pub fn is_persistent(&self) -> bool {
        !matches!(self, Self::EnvVar(_))
    }
}

impl fmt::Display for KeySource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EnvVar(var) => write!(f, "environment variable {var}"),
            Self::OsKeychain { service, account } => {
                write!(f, "OS keychain (service: {service}, account: {account})")
            }
            Self::SystemStore { key_name } => write!(f, "system store ({key_name})"),
            Self::File(path) => write!(f, "key file {}", path.display()),
        }
    }
}
