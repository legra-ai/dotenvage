---
title: Installation
permalink: /installation/
nav_order: 2
grapharch:
  subject: urn:dotenvage:docs:installation
---
# Installation

## CLI (Command Line)

### Using cargo-binstall (Recommended)

The fastest way to install pre-built binaries:

```bash
cargo install cargo-binstall
cargo binstall dotenvage
```

### Using cargo install

Build from source (slower, requires Rust toolchain):

```bash
cargo install dotenvage
```

### Manual Installation

Download pre-built binaries from
[GitHub Releases](https://github.com/legra-ai/dotenvage/releases):

- Linux (x86_64): `dotenvage-x86_64-unknown-linux-gnu.zip`
- Linux (ARM64): `dotenvage-aarch64-unknown-linux-gnu.zip`
- macOS (Apple Silicon): `dotenvage-aarch64-apple-darwin.zip`
- Windows (x86_64): `dotenvage-x86_64-pc-windows-msvc.zip`
- Windows (ARM64): `dotenvage-aarch64-pc-windows-msvc.zip`

## Node.js

```bash
npm install @dotenvage/node
# or
pnpm add @dotenvage/node
# or
yarn add @dotenvage/node
```

## Python

```bash
pip install dotenvage
# or
uv add dotenvage
```

## Rust

Add to your `Cargo.toml`:

```toml
[dependencies]
dotenvage = "0.7"
```
