# dotenvage

[![Crates.io](https://img.shields.io/crates/v/dotenvage.svg)](https://crates.io/crates/dotenvage)
[![npm](https://img.shields.io/npm/v/@dotenvage/node.svg)](https://www.npmjs.com/package/@dotenvage/node)
[![PyPI](https://img.shields.io/pypi/v/dotenvage.svg)](https://pypi.org/project/dotenvage/)
[![Documentation](https://docs.rs/dotenvage/badge.svg)](https://docs.rs/dotenvage)
[![CI](https://github.com/legra-ai/dotenvage/actions/workflows/ci.yml/badge.svg)](https://github.com/legra-ai/dotenvage/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Downloads](https://img.shields.io/crates/d/dotenvage.svg)](https://crates.io/crates/dotenvage)

Dotenv with age encryption: encrypt/decrypt secrets in `.env` files.

Secrets are encrypted to age's hybrid post-quantum recipient
(ML-KEM-768 + X25519). Keys made by older releases are legacy
X25519 keys that can only decrypt: run `dotenvage rekey` to migrate
(see [Key management](docs/key-management.md)).

**The key advantage**: With encrypted secrets, you can safely **commit
all your `.env*` files to version control** - including production
configs, user-specific settings, and files with sensitive data. No
more `.gitignore` juggling or secret management headaches.

## Guides

- [Installation](docs/installation.md)
- [CLI usage](docs/usage.md)
- [Library usage](docs/library-usage.md)
- [File layering](docs/file-layering.md)
- [Key management](docs/key-management.md)
- [Node.js](npm/README.md) and [Next.js](npm/nextjs/README.md)
- [Python](python/README.md)

## Contributing

Contributions are welcome! Please see
[CONTRIBUTING.md](CONTRIBUTING.md) for setup instructions and
guidelines.

## License

Copyright © 2026 DataRoad Inc, Delaware, USA, trading as Legra.

Licensed under either the [MIT license](LICENSE-MIT) or the
[Apache License, Version 2.0](LICENSE-APACHE), at your option.
