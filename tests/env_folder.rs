//! `EnvFolder` reads chosen variables of a folder: by the ordinary file
//! layering, with the key the folder names, without changing the process
//! environment, and without judging values nobody asked for.

use std::path::PathBuf;
use std::{
    env,
    fs,
};

use dotenvage::{
    DecryptFailure,
    EnvFolder,
    FolderVariable,
    SecretManager,
    SecretsError,
};
use serial_test::serial;
use tempfile::TempDir;

/// Every variable that steers file layering or key discovery.
const STEERING: [&str; 32] = [
    "DOTENVAGE_AGE_KEY",
    "AGE_KEY",
    "EKG_AGE_KEY",
    "AGE_KEY_NAME",
    "DOTENVAGE_SYSTEM_STORE_DIR",
    "DOTENVAGE_KEYCHAIN_SERVICE",
    "XDG_STATE_HOME",
    "XDG_CONFIG_HOME",
    "DOTENVAGE_ENV",
    "EKG_ENV",
    "VERCEL_ENV",
    "NODE_ENV",
    "DOTENVAGE_OS",
    "EKG_OS",
    "CARGO_CFG_TARGET_OS",
    "TARGET",
    "RUNNER_OS",
    "DOTENVAGE_ARCH",
    "EKG_ARCH",
    "TARGETARCH",
    "TARGETPLATFORM",
    "RUNNER_ARCH",
    "DOTENVAGE_USER",
    "EKG_USER",
    "GITHUB_ACTOR",
    "GITHUB_TRIGGERING_ACTOR",
    "GITHUB_REPOSITORY_OWNER",
    "DOTENVAGE_VARIANT",
    "EKG_VARIANT",
    "VARIANT",
    "GITHUB_EVENT_NAME",
    "GITHUB_REF",
];

/// A project folder and a key store of its own, with every steering
/// variable removed so the machine running the test has no influence.
struct Project {
    folder: TempDir,
    keys: TempDir,
}

impl Project {
    fn new() -> Self {
        let project = Self {
            folder: TempDir::new().unwrap(),
            keys: TempDir::new().unwrap(),
        };
        unsafe {
            for name in STEERING {
                env::remove_var(name);
            }
            env::set_var("DOTENVAGE_USER", "alice");
            env::set_var("XDG_STATE_HOME", project.keys.path());
            // A service of its own, so no real keychain entry matches.
            env::set_var("DOTENVAGE_KEYCHAIN_SERVICE", "dotenvage-env-folder-test");
        }
        project
    }

    fn file(&self, name: &str, content: &str) -> PathBuf {
        let path = self.folder.path().join(name);
        fs::write(&path, content).unwrap();
        path
    }

    /// Stores a new key under `name` in the project's key store.
    fn key(&self, name: &str) -> SecretManager {
        let key = SecretManager::generate().unwrap();
        key.save_key(self.keys.path().join(format!("{name}.key")))
            .unwrap();
        key
    }

    fn read(&self) -> Vec<FolderVariable> {
        EnvFolder::new(self.folder.path())
            .variables(|name| name.starts_with("WANTED_"))
            .unwrap()
    }
}

fn plain(variables: &[FolderVariable]) -> Vec<(&str, &str)> {
    variables
        .iter()
        .map(|variable| (variable.name(), variable.value().unwrap()))
        .collect()
}

#[test]
#[serial]
fn a_folder_without_files_has_no_variables() {
    assert!(Project::new().read().is_empty());
}

#[test]
#[serial]
fn a_directory_called_env_is_not_a_file_to_read() {
    let project = Project::new();
    fs::create_dir(project.folder.path().join(".env")).unwrap();
    project.file(".env.local", "WANTED_A=local\n");
    assert_eq!(plain(&project.read()), [("WANTED_A", "local")]);
}

#[test]
#[serial]
fn the_more_specific_file_wins_and_is_named() {
    let project = Project::new();
    project.file(".env", "WANTED_A=base\nWANTED_B=base\nOTHER=x\n");
    let local = project.file(".env.local", "WANTED_A=local\n");
    project.file(".env.alice", "WANTED_C=alice\n");

    let variables = project.read();

    assert_eq!(
        plain(&variables),
        [
            ("WANTED_A", "local"),
            ("WANTED_B", "base"),
            ("WANTED_C", "alice")
        ]
    );
    assert_eq!(variables[0].path(), local);
}

#[test]
#[serial]
fn a_file_selects_the_next_one_as_it_does_for_the_loader() {
    let project = Project::new();
    project.file(".env", "NODE_ENV=production\nWANTED_A=base\n");
    project.file(".env.local", "WANTED_A=local\n");
    project.file(".env.production", "VARIANT=docker\nWANTED_A=production\n");
    project.file(".env.docker", "WANTED_B=docker\n");

    let variables = project.read();
    let (loaded, _) = dotenvage::EnvLoader::with_manager(SecretManager::generate().unwrap())
        .collect_all_vars_from_dir(project.folder.path())
        .unwrap();

    assert_eq!(
        plain(&variables),
        [("WANTED_A", "production"), ("WANTED_B", "docker")]
    );
    for (name, value) in plain(&variables) {
        assert_eq!(loaded[name], value);
    }
}

#[test]
#[serial]
fn the_key_named_in_the_folder_decrypts_and_the_environment_stays_as_it_was() {
    let project = Project::new();
    let key = project.key("team/docs");
    project.file(
        ".env",
        &format!(
            "AGE_KEY_NAME=team/docs\nNODE_ENV=production\nWANTED_A={}\n",
            key.encrypt_value("made-up").unwrap()
        ),
    );
    let before: Vec<_> = env::vars_os().collect();

    let variables = project.read();

    assert_eq!(plain(&variables), [("WANTED_A", "made-up")]);
    assert_eq!(env::vars_os().collect::<Vec<_>>(), before);
}

#[test]
#[serial]
fn a_key_name_in_the_process_environment_wins_over_the_folder() {
    let project = Project::new();
    let key = project.key("mine");
    project.file(
        ".env",
        &format!(
            "AGE_KEY_NAME=absent\nWANTED_A={}\n",
            key.encrypt_value("made-up").unwrap()
        ),
    );
    unsafe { env::set_var("AGE_KEY_NAME", "mine") };
    assert_eq!(plain(&project.read()), [("WANTED_A", "made-up")]);
}

#[test]
#[serial]
fn an_unreadable_value_nobody_asked_for_is_left_alone() {
    let project = Project::new();
    let key = project.key("dotenvage/dotenvage");
    let stranger = SecretManager::generate().unwrap();
    project.file(
        ".env",
        &format!(
            "FOREIGN={}\nBROKEN=\"never closed\nWANTED_A={}\n",
            stranger.encrypt_value("other").unwrap(),
            key.encrypt_value("made-up").unwrap()
        ),
    );
    assert_eq!(plain(&project.read()), [("WANTED_A", "made-up")]);
}

#[test]
#[serial]
fn a_wanted_value_for_another_key_is_reported_beside_the_readable_ones() {
    let project = Project::new();
    project.key("dotenvage/dotenvage");
    let stranger = SecretManager::generate().unwrap();
    let path = project.file(
        ".env",
        &format!(
            "WANTED_A={}\nWANTED_B=plain\n",
            stranger.encrypt_value("other").unwrap()
        ),
    );

    let variables = project.read();

    assert_eq!(variables[0].path(), path);
    assert!(matches!(
        variables[0].value(),
        Err(SecretsError::UndecryptableValue {
            variable,
            reason: DecryptFailure::NoMatchingIdentity,
            ..
        }) if variable == "WANTED_A"
    ));
    assert_eq!(variables[1].value().unwrap(), "plain");
}

#[test]
#[serial]
fn a_missing_key_is_reported_for_the_encrypted_value_only() {
    let project = Project::new();
    let stranger = SecretManager::generate().unwrap();
    project.file(
        ".env",
        &format!(
            "AGE_KEY_NAME=absent\nWANTED_A={}\nWANTED_B=plain\n",
            stranger.encrypt_value("other").unwrap()
        ),
    );

    let variables = project.read();

    assert!(matches!(
        variables[0].value(),
        Err(SecretsError::KeyLoadFailed(_))
    ));
    assert_eq!(variables[1].value().unwrap(), "plain");
}

#[test]
#[serial]
fn no_key_is_looked_for_when_nothing_wanted_is_encrypted() {
    let project = Project::new();
    let stranger = SecretManager::generate().unwrap();
    project.file(
        ".env",
        &format!(
            "OTHER={}\nWANTED_A=plain\n",
            stranger.encrypt_value("other").unwrap()
        ),
    );
    // A key that cannot be parsed would fail any key search.
    unsafe { env::set_var("AGE_KEY", "not a key") };
    let variables = project.read();
    unsafe { env::remove_var("AGE_KEY") };
    assert_eq!(plain(&variables), [("WANTED_A", "plain")]);
}

#[test]
#[serial]
fn printing_a_variable_for_debugging_leaves_its_value_out() {
    let project = Project::new();
    project.file(".env", "WANTED_A=made-up\n");
    let printed = format!("{:?}", project.read());
    assert!(printed.contains("WANTED_A"), "{printed}");
    assert!(!printed.contains("made-up"), "{printed}");
}
