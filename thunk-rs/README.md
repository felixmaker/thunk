# thunk-rs

`build.rs` adapter for compiling Rust `*-pc-windows-msvc` projects to run on older Windows versions using [VC-LTL5](https://github.com/Chuyu-Team/VC-LTL5) and [YY-Thunks](https://github.com/Chuyu-Team/YY-Thunks).

## What It Does

- Resolves VC-LTL5 and YY-Thunks from `VC_LTL`/`YY_THUNKS` environment variables, the global cache (shared with `thunk-cli`), or downloads them using the enabled backend.
- Reads version metadata and internal library/object paths from `manifest.json` with optional SHA-256 verification.
- Verifies target library directories and `.obj` files exist before emitting `cargo::rustc-link-search` and `cargo::rustc-link-arg` directives.

Note: `thunk-rs` cannot guarantee that every crate or application compiles or runs cleanly on older Windows versions. Test on the target OS.

## Usage

Add `thunk-rs` as a build dependency:

```sh
cargo add thunk-rs --build
```

Create `build.rs`:

```rust,ignore
fn main() {
    thunk::thunk();
}
```

## Features

### Target OS
- `win2k` (alias: `windows_2000`): Windows 2000 (YY-Thunks is x86 only).
- `xp` (alias: `windows_xp`): Windows XP (default).
- `vista` (alias: `windows_vista`): Windows Vista.
- `win7`: Windows 7.
- `win8`: Windows 8.
- `win10_10240` (alias: `win10`): Windows 10 (1507).
- `win10_19041`: Windows 10 (20H1).

### Download Backend
- `external-download`: Downloads and extracts using external `curl` and `7z` (default via `default-download`).
- `native-download`: Downloads and extracts in Rust using `reqwest`, `sevenz-rust2`, and `zip` (takes priority if both are enabled).
- Disabling default features without enabling either backend works offline when `VC_LTL`/`YY_THUNKS` or the global cache already exist.

### Other
- `vc_ltl_only`: Enables VC-LTL5 only (skips YY-Thunks).
- `lib`: Skips setting `/SUBSYSTEM` when building a library.
- `subsystem_windows`: Sets `/SUBSYSTEM:WINDOWS` and `/ENTRY:mainCRTStartup` for release builds.

## Environment Variables

- `VC_LTL` / `YY_THUNKS`: Local pre-extracted VC-LTL5 / YY-Thunks directory (skips download).
- `VC_LTL_URL` / `YY_THUNKS_URL`: Override download URLs.
- `VC_LTL_DOWNLOAD_VERSION` / `YY_THUNKS_DOWNLOAD_VERSION`: Override download versions.
- `THUNK_CACHE_DIR`: Override the global cache directory.
- `THUNK_MANIFEST_URL`: Override the remote `manifest.json` URL.

See the root [README.md](../README.md) ([中文文档](../readme-chinese.md)) for full documentation and acknowledgements.
