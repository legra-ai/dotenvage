---
title: Library Usage
permalink: /library-usage/
nav_order: 4
grapharch:
  subject: urn:dotenvage:docs:library-usage
---
# Library Usage

## Rust

```rust,no_run
use dotenvage::{SecretManager, EnvLoader};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load env files with auto-decryption
    EnvLoader::new()?.load()?;

    // Write/update a variable via the library API (auto-encrypts sensitive keys)
    let loader = EnvLoader::new()?;
    loader.set_var_in_file("LEGRA_PASSPHRASE", "super-secret", ".env.local")?;

    // Get all variable names (functional style)
    let vars = EnvLoader::new()?.get_all_variable_names()?.join(", ");

    // Encrypt and decrypt values
    let manager = SecretManager::generate()?;
    let enc = manager.encrypt_value("secret")?;
    let dec = manager.decrypt_value(&enc)?;

    // Generate key and save to OS keychain (programmatic API)
    use dotenvage::{KeyGenOptions, KeyStoreTarget};
    let result = SecretManager::generate_and_save(KeyGenOptions {
        target: KeyStoreTarget::OsKeychain,
        key_name: Some("myproject/myapp".into()),
        file_path: None,
        force: false,
    })?;
    println!("Public key: {}", result.public_key);

    // Check if key exists in system store
    if SecretManager::key_exists_in_system_store() {
        let mgr = SecretManager::load_from_system_store()?;
        // daemon can now decrypt secrets
    }

    // Migrate every .env* file in the current directory to a new
    // post-quantum key (legacy X25519 keys can only decrypt)
    use dotenvage::RekeyOptions;
    let report = SecretManager::rekey(RekeyOptions::default())?;
    println!("Old key backed up to {}", report.backup_path.display());

    Ok(())
}
```

### Reading a few variables of somebody else's folder

A tool that looks for its own variables in a project it doesn't own can use
`EnvFolder`. It follows the same [file layering](file-layering.md) as
`EnvLoader`, and differs in three ways:

- It never changes the process environment.
- It looks for a key only when a variable you asked for is encrypted. It uses
  the `AGE_KEY_NAME` in that folder's `.env.local` or `.env`, unless the
  process environment already has one.
- A value it can't decrypt is an error on that variable only. Values you
  didn't ask for are never decrypted, so they can't fail the read.

```rust,no_run
use dotenvage::EnvFolder;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = EnvFolder::new("../some-project");
    for variable in folder.variables(|name| name.starts_with("MYAPP_"))? {
        match variable.value() {
            Ok(value) => println!("{}: {} characters", variable.name(), value.len()),
            Err(error) => eprintln!("{}: {error}", variable.name()),
        }
    }
    Ok(())
}
```

It reads the given folder only, not the folders above it, and doesn't include
variables of the process environment. A layering setting such as `NODE_ENV` is
ignored when it's encrypted.

## Node.js

```javascript
const { SecretManager, EnvLoader } = require("@dotenvage/node");

// Load env files with auto-decryption
const loader = new EnvLoader();
loader.load();

// Get all variables
const vars = loader.getAllVariables();
console.log(vars);

// Encrypt and decrypt values
const manager = SecretManager.generate();
const encrypted = manager.encryptValue("secret");
const decrypted = manager.decryptValue(encrypted);
```

## Python

```python
from dotenvage import SecretManager, EnvLoader

# Load env files with auto-decryption
loader = EnvLoader()
loader.load()

# Get all variables
vars = loader.get_all_variables()
print(vars)

# Encrypt and decrypt values
manager = SecretManager.generate()
encrypted = manager.encrypt_value("secret")
decrypted = manager.decrypt_value(encrypted)
```
