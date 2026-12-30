# thunk: Thunk the Rust program to support old Windows platforms!

## How does it work?

Thunk uses [VC-LTL5](https://github.com/Chuyu-Team/VC-LTL5) and [YY-Thunks](https://github.com/Chuyu-Team/YY-Thunks) to build program that supports even Windows XP. So, how does it work?

 - Add VC-LTL to the library search path
 - Use YY-Thunks to remedy API that old platform that does not exist

Note: Thunk does not guarantee the compiled program work or work accurately on old platforms. 
**USE AT YOUR OWN RISK!**

## Usage

Step1: Ensure command line tools `curl` and `7z` can be found in `PATH` (only needed when using the default `external-download` backend and `VC_LTL` / `YY_THUNKS` are not set in environment variables). Alternatively, enable the `native-download` feature to download and extract in Rust without external tools.

Step2: Add thunk as a build dependency:

```
cargo add thunk-rs --build
```

Step3: Create a build script build.rs:

```rust,ignore
fn main() {
    thunk::thunk();
}
```

Then, your program should run on Windows XP.

## Feature

### Target OS
 - `win2k` (alias: `windows_2000`): Enables VC-LTL5 and YY-Thunks to support Windows 2000 (x86 only for YY-Thunks)
 - `xp` (alias: `windows_xp`): Enables VC-LTL5 and YY-Thunks to support Windows XP (default)
 - `vista` (alias: `windows_vista`): Enables VC-LTL5 and YY-Thunks to support Windows Vista
 - `win7`: Enables VC-LTL5 and YY-Thunks to support Windows 7
 - `win8`: Enables VC-LTL5 and YY-Thunks to support Windows 8
 - `win10_10240` (alias: `win10`): Enables VC-LTL5 and YY-Thunks to support Windows 10 (1507)
 - `win10_19041`: Enables VC-LTL5 and YY-Thunks to support Windows 10 (20H1)

### Download backend
 - `external-download`: Downloads and extracts with external `curl` and `7z` (default via `default-download`)
 - `native-download`: Downloads and extracts in Rust using `reqwest`, `sevenz-rust2`, and `zip` (takes priority over `external-download` if both are enabled)
 - Disabling default features without enabling either download backend works when `VC_LTL` / `YY_THUNKS` environment variables point to local directories.

### Other
 - `vc_ltl_only`: Enables VC-LTL5 only to make the final executable run without VC runtime installed.
 - `lib`: Enables this when compiling a library.
 - `subsystem_windows`: Enables this when you want to hide console (release builds).

## Environment Variables

 - `VC_LTL` / `YY_THUNKS`: Path to a local pre-extracted VC-LTL5 / YY-Thunks directory (skips downloading).
 - `VC_LTL_URL` / `YY_THUNKS_URL`: Override download URLs.
 - `VC_LTL_DOWNLOAD_VERSION` / `YY_THUNKS_DOWNLOAD_VERSION`: Override default download versions.

## Test Status

 - VC-LTL5: >= 5.1.1-Beta2 (default download: 5.3.1)
 - YY-Thunks: >= 1.1.1-Beta1 (default download: 1.1.9)
