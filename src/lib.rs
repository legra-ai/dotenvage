#![warn(missing_docs)]
#![warn(clippy::missing_errors_doc)]
#![warn(clippy::missing_panics_doc)]
#![warn(clippy::missing_safety_doc)]
#![doc = include_str!("../README.md")]

pub mod error;
pub mod folder;
pub mod key;
pub mod key_source;
pub mod loader;
pub mod manager;
pub mod patterns;
pub mod rekey;
mod scope;

pub use crate::error::{
    DecryptFailure,
    SecretsError,
    SecretsResult,
};
pub use crate::folder::{
    EnvFolder,
    FolderVariable,
};
pub use crate::key::{
    AgeKey,
    AgeKeyKind,
};
pub use crate::key_source::KeySource;
pub use crate::loader::{
    Arch,
    AutoDetectPatterns,
    CouldBeSecret,
    EnvLoader,
    NonSecret,
    Os,
    Secret,
};
pub use crate::manager::{
    KeyGenOptions,
    KeyGenResult,
    KeyLocation,
    KeyStoreTarget,
    SecretManager,
};
pub use crate::rekey::{
    RekeyOptions,
    RekeyPlan,
    RekeyReport,
    RekeyedFile,
    RekeyedVariable,
};
