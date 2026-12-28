//! The settings that steer file layering and key discovery.

use std::collections::HashMap;

/// The process environment, seen through settings read from files.
///
/// A folder's own files may name the environment, the user, or the key
/// that apply to them. Holding those here lets a reader follow them
/// without writing to the process environment.
#[derive(Debug, Default)]
pub(crate) struct EnvScope {
    // bounded: the few layering and key discovery settings
    settings: HashMap<String, String>,
}

impl EnvScope {
    /// Returns the setting read from a file, else the process variable.
    pub(crate) fn var(&self, name: &str) -> Option<String> {
        self.settings
            .get(name)
            .cloned()
            .or_else(|| std::env::var(name).ok())
    }

    /// Like [`var`](Self::var), treating an empty value as absent.
    pub(crate) fn filled(&self, name: &str) -> Option<String> {
        self.var(name).filter(|value| !value.is_empty())
    }

    /// Records a setting read from a file, replacing an earlier one.
    pub(crate) fn set(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.settings.insert(name.into(), value.into());
    }

    /// The settings recorded from files.
    pub(crate) fn into_settings(self) -> HashMap<String, String> {
        self.settings
    }
}
