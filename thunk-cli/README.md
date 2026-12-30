# thunk-cli

Command-line tool (`thunk` / `cargo-thunk`) for compiling Rust `*-pc-windows-msvc` projects to run on older Windows versions (2000 / XP / Vista / 7 / 8 / 10) using [VC-LTL5](https://github.com/Chuyu-Team/VC-LTL5) and [YY-Thunks](https://github.com/Chuyu-Team/YY-Thunks).

`native-download` is enabled by default, so external `curl` and `7z` are not required.

## Install

```sh
cargo install thunk-cli
```

## Quick Start

```sh
# Build for Windows XP (x86) in release mode
cargo thunk --os xp --arch x86 --release

# GUI application on Windows 7
cargo thunk --os win7 --subsystem windows --release

# Shared library on Windows 10 with extra cargo arguments
cargo thunk --os win10 --lib -- --features my-feature

# VC-LTL5 only (skip YY-Thunks)
cargo thunk --os win7 --vc-ltl-only --release

# Inspect resolved paths and flags without running cargo build
cargo thunk --os xp --arch x86 --release --dry-run
```

## Cache Management

```sh
# Refresh manifest.json from the remote repository
thunk cache update

# Update manifest.json and install default verified components
thunk install --update

# Install only VC-LTL5 (latest verified from manifest.json)
thunk install --vc-ltl

# List cached versions / show cache directory / clean cache
thunk cache list
thunk cache path
thunk cache clean
```

See the root [README.md](../README.md) ([中文文档](../readme-chinese.md)) for full options, environment variables, and acknowledgements.
