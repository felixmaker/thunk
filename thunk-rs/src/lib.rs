#![doc = include_str!("../README.md")]

use std::{
    env, fs,
    path::{Path, PathBuf},
    thread,
};

#[cfg(feature = "native-download")]
mod native;

#[cfg(all(feature = "external-download", not(feature = "native-download")))]
mod external;

#[cfg(feature = "native-download")]
use native::download_and_extract;

#[cfg(all(feature = "external-download", not(feature = "native-download")))]
use external::download_and_extract;

#[cfg(not(any(feature = "native-download", feature = "external-download")))]
#[allow(unreachable_code)]
fn download_and_extract(
    _url: &str,
    _out_dir: &Path,
    _unpack_dir: &Path,
    _compressed_type: CompressedType,
) {
    panic!(
        "No download backend enabled! Enable either 'native-download' or 'external-download', or set VC_LTL/YY_THUNKS."
    );
}

const VC_LTL_DOWNLOAD_VERSION_DEFAULT: &str = "5.3.1";
const YY_THUNKS_DOWNLOAD_VERSION_DEFAULT: &str = "1.1.9";

/// This function should be call in build.rs.
pub fn thunk() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap();

    if target_os != "windows" || target_env != "msvc" {
        println!("cargo::warning=Skipped! Only Windows(MSVC) is supported!");
        return;
    }

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Enable VC-LTL5
    let vc_ltl_arch = if target_arch == "x86" { "Win32" } else { "x64" };
    let vc_ltl_platform = if cfg!(feature = "xp") || cfg!(feature = "win2k") {
        if vc_ltl_arch == "Win32" {
            "5.1.2600.0"
        } else {
            "5.2.3790.0"
        }
    } else if cfg!(feature = "vista") || cfg!(feature = "win7") {
        "6.0.6000.0"
    } else if cfg!(feature = "win8") {
        "6.2.9200.0"
    } else if cfg!(feature = "win10_10240") {
        "10.0.10240.0"
    } else if cfg!(feature = "win10_19041") {
        "10.0.19041.0"
    } else if cfg!(feature = "vc_ltl_only") {
        "6.0.6000.0"
    } else {
        println!("cargo::warning=VC-LTL5 Skipped: Nothing to do!");
        return;
    };

    thread::scope(|s| {
        s.spawn(|| {
            println!("cargo::rerun-if-env-changed=VC_LTL_DOWNLOAD_VERSION");
            let vcltl_download_version = env::var("VC_LTL_DOWNLOAD_VERSION")
                .unwrap_or_else(|_| VC_LTL_DOWNLOAD_VERSION_DEFAULT.to_string());

            let vc_ltl = get_or_download(
                "VC_LTL",
                "VC_LTL_URL",
                &format!(
                    "https://github.com/Chuyu-Team/VC-LTL5/releases/download/v{}/VC-LTL-Binary.7z",
                    vcltl_download_version
                ),
                &out_dir,
                &format!("VC-LTL-{}", vcltl_download_version),
                CompressedType::SevenZip,
            );

            let vc_ltl_path = vc_ltl.join(format!(
                "TargetPlatform/{}/lib/{}",
                vc_ltl_platform, vc_ltl_arch
            ));

            println!("cargo::rustc-link-search={}", vc_ltl_path.to_string_lossy());
            println!(
                "cargo::warning=VC-LTL5 Enabled: {}({})",
                vc_ltl_platform, vc_ltl_arch
            );
        });

        s.spawn(|| {
            if cfg!(feature = "vc_ltl_only") {
                println!("cargo::warning=YY-Thunks Skipped: Nothing to do!!");
                return;
            }

            // Enable YY-Thunks
            let yy_thunks_arch = if target_arch == "x86" { "x86" } else { "x64" };
            let yy_thunks_platform = if cfg!(feature = "win2k") {
                if target_arch == "x86" {
                    "Win2K"
                } else {
                    println!(
                        "cargo::warning=YY-Thunks Skipped: Windows 2000 is only supported on x86!"
                    );
                    return;
                }
            } else if cfg!(feature = "xp") {
                "WinXP"
            } else if cfg!(feature = "vista") {
                "Vista"
            } else if cfg!(feature = "win7") {
                "Win7"
            } else if cfg!(feature = "win8") {
                "Win8"
            } else if cfg!(feature = "win10_10240") {
                "Win10.0.10240"
            } else if cfg!(feature = "win10_19041") {
                "Win10.0.19041"
            } else {
                println!("cargo::warning=YY-Thunks Skipped: Nothing to do!!");
                return;
            };

            println!("cargo::rerun-if-env-changed=YY_THUNKS_DOWNLOAD_VERSION");
            let yy_thunks_download_version = env::var("YY_THUNKS_DOWNLOAD_VERSION")
                .unwrap_or_else(|_| YY_THUNKS_DOWNLOAD_VERSION_DEFAULT.to_string());
            let yy_thunks = get_or_download(
                "YY_THUNKS",
                "YY_THUNKS_URL",
                &format!(
                    "https://github.com/Chuyu-Team/YY-Thunks/releases/download/v{}/YY-Thunks-Objs.zip",
                    yy_thunks_download_version
                ),
                &out_dir,
                &format!("YY-Thunks-{}", yy_thunks_download_version),
                CompressedType::Zip,
            );

            let yy_thunks = yy_thunks.join(format!(
                "objs/{}/YY_Thunks_for_{}.obj",
                yy_thunks_arch, yy_thunks_platform
            ));

            println!("cargo::rustc-link-arg={}", yy_thunks.to_string_lossy());
            println!(
                "cargo::warning=YY-Thunks Enabled: {}({})",
                yy_thunks_platform, yy_thunks_arch
            );
            // Return if is lib mode
            if cfg!(feature = "lib") {
                println!("cargo::warning=Lib Mode Enabled!");
                return;
            }

            // Set subsystem to windows
            let os_version = if cfg!(feature = "win2k") && target_arch == "x86" {
                ",5.00"
            } else if cfg!(feature = "xp") {
                if target_arch == "x86" {
                    ",5.01"
                } else {
                    ",5.02"
                }
            } else {
                ""
            };

            if cfg!(feature = "subsystem_windows") && env::var("PROFILE").unwrap() != "debug" {
                println!("cargo::rustc-link-arg=/SUBSYSTEM:WINDOWS{}", os_version);
                println!("cargo::rustc-link-arg=/ENTRY:mainCRTStartup");
                println!("cargo::warning=Subsystem is set to WINDOWS");
            } else {
                println!("cargo::rustc-link-arg=/SUBSYSTEM:CONSOLE{}", os_version);
            }
        });
    });
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn get_or_download(
    env_path: &str,
    env_url: &str,
    default_url: &str,
    out_dir: &Path,
    unpack_name: &str,
    compressed_type: CompressedType,
) -> PathBuf {
    println!("cargo::rerun-if-env-changed={}", env_path);
    println!("cargo::rerun-if-env-changed={}", env_url);

    if let Ok(path) = env::var(env_path) {
        return PathBuf::from(path);
    }

    let unpack_dir = out_dir.join(unpack_name);

    // Skip download if unpack dir exists.
    if unpack_dir.exists() {
        return unpack_dir;
    }

    let url = env::var(env_url).unwrap_or_else(|_| default_url.to_string());

    let tmp_dir = out_dir.join(format!("{}.tmp", unpack_name));
    let _ = fs::remove_dir_all(&tmp_dir);
    let _guard = TempDirGuard(tmp_dir.clone());

    download_and_extract(&url, out_dir, &tmp_dir, compressed_type);

    fs::rename(&tmp_dir, &unpack_dir).unwrap_or_else(|err| {
        if !unpack_dir.exists() {
            panic!(
                "Failed to move extracted archive from {:?} to {:?}: {}",
                tmp_dir, unpack_dir, err
            );
        }
    });

    unpack_dir
}

pub(crate) enum CompressedType {
    SevenZip,
    Zip,
}
