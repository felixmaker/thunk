# thunk

[中文文档](./readme-chinese.md)

`thunk` helps compile Rust programs targeting `*-pc-windows-msvc` so they can run on older Windows releases such as Windows 2000, XP, Vista, 7, 8, and early Windows 10.

It does not guarantee that every program or dependency will compile or behave identically on older Windows systems. Test your binaries on the target OS.

## What Problem Does It Solve?

Recent Rust toolchains and MSVC CRTs target newer Windows versions by default:

1. **Missing Win32 APIs**: Binaries compiled with modern Rust/MSVC reference APIs that do not exist on Windows XP/Vista/7, causing startup failures.
2. **VC Runtime Dependency**: Executables normally require the matching Visual C++ Redistributable to be installed on the target machine.
3. **Manual Toolchain Setup**: Downloading, extracting, and passing [VC-LTL5](https://github.com/Chuyu-Team/VC-LTL5) library paths, [YY-Thunks](https://github.com/Chuyu-Team/YY-Thunks) object files, and `/SUBSYSTEM` linker flags manually is error-prone and repetitive.
4. **Target Isolation & Reproducibility**: `thunk` applies linker flags via target-scoped `CARGO_ENCODED_RUSTFLAGS` (preserving spaces in Windows paths without affecting host `build.rs` or proc-macros), caches components globally, and resolves versions and file layouts through a validated `manifest.json` with optional SHA-256 verification.

## How It Works

- Adds the matching **VC-LTL5** library directory to the linker search path to drop the external VC runtime dependency and target older OS CRTs.
- Links the matching **YY-Thunks** object file to polyfill missing Win32 APIs on older Windows versions (can be skipped with `vc_ltl_only` / `--vc-ltl-only`).
- Sets the appropriate `/SUBSYSTEM` linker flag (and `/ENTRY:mainCRTStartup` for GUI applications), unless building a library.

## Workspace Structure

| Crate | Purpose |
| --- | --- |
| `thunk-core` | Shared target/path mappings, `manifest.json` loading, global cache management, download/extraction backends, and SHA-256 verification. |
| `thunk-cli` | Standalone CLI (`thunk` and `cargo-thunk` subcommand) for zero-invasive builds and local cache management. |
| `thunk-rs` | Lightweight `build.rs` library adapter that reuses `thunk-core` and global caches. |

## Usage as a CLI (`thunk-cli`)

`thunk-cli` enables the built-in Rust download backend (`native-download`) by default, so you do **not** need `curl` or `7z` installed, and you do **not** need to modify the target project's `Cargo.toml` or add a `build.rs`.

### Install

```sh
cargo install thunk-cli
```

This installs both `thunk` and `cargo-thunk` (enabling `cargo thunk ...`).

### Build a Project

```sh
# Build for Windows XP (x86) in release mode (no `--` needed for --release)
cargo thunk --os xp --arch x86 --release

# Equivalent standalone invocation
thunk --os xp --arch x86 --release

# GUI application (hides console window) for Windows 7
cargo thunk --os win7 --subsystem windows --release

# Shared library for Windows 10, forwarding extra flags to cargo build
cargo thunk --os win10 --lib -- --features my-feature

# VC-LTL5 only (skip YY-Thunks)
cargo thunk --os win7 --vc-ltl-only --release

# Inspect resolved paths, flags, and command without building
cargo thunk --os xp --arch x86 --release --dry-run
```

### Manage Local Cache and `manifest.json`

Components are cached in `%LOCALAPPDATA%\thunk` (Windows), `~/Library/Caches/thunk` (macOS), or `$XDG_CACHE_HOME/thunk` (`~/.cache/thunk`) on Linux. Override with `--cache-dir` or `THUNK_CACHE_DIR`.

```sh
# Fetch the latest verified manifest.json from the repository
thunk cache update

# Download both default verified components (or update manifest first)
thunk install --update

# Download only VC-LTL5 (defaults to latest verified version from manifest.json)
thunk install --vc-ltl

# Download a specific version or force re-download
thunk install --vc-ltl 5.3.1 --force

# List cached versions / print cache path / clean cache
thunk cache list
thunk cache path
thunk cache clean
```

### Common Build Options

| Option | Description | Default |
| --- | --- | --- |
| `-o, --os <OS>` | Target OS: `win2k`, `xp`, `vista`, `win7`, `win8`, `win10`, `20h1` | `xp` |
| `-a, --arch <ARCH>` | Target arch: `x86`, `x64`, `arm64` | Current host arch |
| `-r, --release` | Forward `--release` to `cargo build` | Off |
| `--lib` | Build a shared library (ignores `--subsystem`) | Off |
| `-s, --subsystem <SUB>` | Linker subsystem: `console`, `windows` | `console` |
| `--vc-ltl-only` | Enable VC-LTL5 only (skip YY-Thunks) | Off |
| `--vc-ltl-version <VER>` | Override VC-LTL5 version | From `manifest.json` |
| `--yy-thunks-version <VER>` | Override YY-Thunks version | From `manifest.json` |
| `--target-dir <PATH>` | Override Cargo target directory | `./target/win<os>_build` |
| `--cache-dir <PATH>` | Override global cache directory | Platform cache dir |
| `--offline` | Fail instead of downloading missing components | Off |
| `--dry-run` | Print resolved paths, flags, and command without building | Off |
| `-q, --quiet` | Suppress informational output from `thunk` | Off |

Run `thunk --help` or `thunk <subcommand> --help` for full details.

## Usage as a Build Dependency (`thunk-rs`)

Add `thunk-rs` as a build dependency:

```sh
cargo add thunk-rs --build
```

Create `build.rs`:

```rust
fn main() {
    thunk::thunk();
}
```

By default, `thunk-rs` enables `xp` and `external-download` (uses `curl` and `7z` if components are not already in `VC_LTL`/`YY_THUNKS` or the global cache populated by `thunk-cli`). To download and extract without external tools:

```toml
[build-dependencies]
thunk-rs = { version = "0.3", features = ["native-download"] }
```

To run completely offline without compiling any download backend:

```toml
[build-dependencies]
thunk-rs = { version = "0.3", default-features = false, features = ["xp"] }
```

See [thunk-rs/README.md](./thunk-rs/README.md) for the complete feature list.

## Environment Variables

| Variable | Description |
| --- | --- |
| `VC_LTL` / `YY_THUNKS` | Path to a pre-extracted local VC-LTL5 / YY-Thunks directory (skips download). |
| `VC_LTL_URL` / `YY_THUNKS_URL` | Override download URLs (skips manifest SHA-256 check). |
| `VC_LTL_DOWNLOAD_VERSION` / `YY_THUNKS_DOWNLOAD_VERSION` | Override component versions. |
| `THUNK_CACHE_DIR` | Override the global cache directory. |
| `THUNK_MANIFEST_URL` | Override the remote `manifest.json` URL fetched by `thunk cache update`. |

## Supported Targets

| OS | x86 | x64 | ARM64 |
| --- | --- | --- | --- |
| Windows 2000 | VC-LTL5 + YY-Thunks | VC-LTL5 only | - |
| Windows XP | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | - |
| Windows Vista | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | - |
| Windows 7 | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | - |
| Windows 8 | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | - |
| Windows 10 (1507) | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | VC-LTL5 only |
| Windows 10 (20H1) | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | VC-LTL5 only |

## Acknowledgements

This project builds directly on the following upstream projects and crates:

- [VC-LTL5](https://github.com/Chuyu-Team/VC-LTL5) — lightweight VC runtime libraries for older Windows targets.
- [YY-Thunks](https://github.com/Chuyu-Team/YY-Thunks) — API thunking object files enabling modern binaries to run on older Windows versions.
- Core Rust dependencies: [clap](https://github.com/clap-rs/clap), [anyhow](https://github.com/dtolnay/anyhow), [serde](https://github.com/serde-rs/serde), [serde_json](https://github.com/serde-rs/json), [sha2](https://github.com/RustCrypto/hashes), and (for `native-download`) [reqwest](https://github.com/seanmonstar/reqwest), [sevenz-rust2](https://github.com/hasenbanck/sevenz-rust2), and [zip](https://github.com/zip-rs/zip2).

## Contributors

Thanks to everyone who has contributed to `thunk`:

- [@In-line](https://github.com/In-line) — feature-gated download backends, updated dependencies, and clippy fixes (#33).
- [@stevefan1999-personal](https://github.com/stevefan1999-personal) — pure-Rust download/extraction groundwork (#17).

See the full [contributors graph](https://github.com/felixmaker/thunk/graphs/contributors) on GitHub.

## License

Dual-licensed under [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0) or [MIT](https://opensource.org/licenses/MIT).
