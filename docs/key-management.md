---
title: Key Management
permalink: /key-management/
nav_order: 6
grapharch:
  subject: urn:dotenvage:docs:key-management
---
# Key Management

## Key type

Keys are age hybrid post-quantum identities: ML-KEM-768 combined
with X25519 through HPKE, age's native `pq` recipient type.
Identities look like `AGE-SECRET-KEY-PQ-1...` and recipients like
`age1pq1...`. `dotenvage keygen` always creates this kind of key.

Legacy X25519 identities (`AGE-SECRET-KEY-1...`) still load, but
only to decrypt. Encrypting with a legacy key fails with an error
asking you to run `dotenvage rekey`.

## Migrating with `rekey`

`dotenvage rekey` replaces the current key (legacy or
post-quantum) with a new post-quantum key:

```bash
# Every .env and .env.* file in the current directory
dotenvage rekey

# Only the named files
dotenvage rekey .env .env.production

# Current key only lives in an env var: also write the new key
dotenvage rekey --new-key-file ~/.local/state/myapp/new.key
```

The command:

1. Loads the current key through the discovery chain below and
   generates a new post-quantum key.
2. Decrypts and re-encrypts every encrypted value in memory, and
   checks each new value opens with the new key and not the old
   one. If any value fails to decrypt, it names the file and
   variable and writes nothing.
3. Backs up the current key to `<key store path>.legacy` (or
   `.legacy.N` if that exists), never overwriting a backup.
4. Replaces the key in the store it was loaded from and in every
   other key store (OS keychain, system store, key file) that held
   the same key.
5. Rewrites the changed files in place, keeping comments, order
   and every unencrypted value.

It prints the backup path, the stores it updated, the new
recipient and every re-encrypted variable. Delete the `.legacy`
backup once you have verified the migration and updated any copies
of the key held elsewhere (CI secrets, deployment env vars).

## Key discovery

Keys are discovered in this priority order:

1. **`DOTENVAGE_AGE_KEY`** env var (full identity string)
2. **`AGE_KEY`** env var (full identity string)
3. **`EKG_AGE_KEY`** env var (for EKG project compatibility)
4. **OS user keychain** (via the
   [keyring](https://crates.io/crates/keyring) crate):
   - macOS: Login Keychain
   - Linux: kernel keyutils (no D-Bus required)
   - Windows: Credential Manager
5. **System-level store** (for daemon processes):
   - macOS: System Keychain first, then file fallback at
     `/etc/dotenvage/<key-name>.key`
   - Linux: `/etc/dotenvage/<key-name>.key`
   - Windows: `%ProgramData%\dotenvage\<key-name>.key`
6. **`AGE_KEY_NAME`** from .env → key file at
   `$XDG_STATE_HOME/{AGE_KEY_NAME}.key`
7. **Default**: `~/.local/state/{CARGO_PKG_NAME}/dotenvage.key`

Use `dotenvage keygen --store <target>` to control where new
keys are stored:

```bash
# User key file (default)
dotenvage keygen --store file

# OS user keychain
dotenvage keygen --store os

# Both user keychain and file
dotenvage keygen --store both

# System-level store (for daemons, requires sudo/admin)
sudo dotenvage keygen --store system
```

## Daemon key management

For system daemons (launchd daemons, systemd system services,
Windows services) that start at boot without a user session,
store the key in the system-level store:

```bash
# Store existing key in system-level store
sudo dotenvage keygen --store system
```

The daemon then discovers the key automatically via step 5 in
the discovery chain — no environment variable embedding needed.

## Custom system store directory

Set `DOTENVAGE_SYSTEM_STORE_DIR` when the file-based system store
should live outside the platform default location.

```bash
# Example: co-locate the dotenvage system key with your daemon config
DOTENVAGE_SYSTEM_STORE_DIR=/etc/myapp
```

When this variable is set, dotenvage loads and writes the system
store key at:

- Unix: `$DOTENVAGE_SYSTEM_STORE_DIR/<key-name>.key`
- Windows: `%DOTENVAGE_SYSTEM_STORE_DIR%\<key-name>.key`

This is useful for service deployments that keep all persistent
state under an application-specific directory instead of the shared
default.

You can place `DOTENVAGE_SYSTEM_STORE_DIR` in `.env` or
`.env.local`. dotenvage resolves it before key loading, just like
`AGE_KEY_NAME`.

## macOS daemon fallback behavior

On macOS, dotenvage now checks the System Keychain first for
system-level keys. If the key is not present there, it falls back
to the file-based system store.

This supports launchd daemons and other non-interactive processes
that may not have permission to read from the System Keychain but
can still access a root-managed key file.

## Project-Specific Keys

For multi-project setups, configure in `.env`:

```bash
# .env (committed, not secret)
AGE_KEY_NAME=myproject/myapp
```

Key stored at: `~/.local/state/myproject/myapp.key`

## XDG Base Directories

- Prefers `$XDG_STATE_HOME`
- Falls back to `~/.local/state`
- Or `$XDG_CONFIG_HOME` / `~/.config` (legacy)

## CI/CD

Set `DOTENVAGE_AGE_KEY`, `AGE_KEY`, or `EKG_AGE_KEY` in CI secrets:

```yaml
env:
  DOTENVAGE_AGE_KEY: ${{ secrets.AGE_KEY }}
```
