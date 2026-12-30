#![doc = include_str!("../README.md")]

use std::{env, path::PathBuf, thread};

use thunk_core::{
    resolve_component, resolve_component_target_path, resolve_version, Component, TargetArch,
    TargetOs, ENV_VAR_CACHE_DIR, ENV_VAR_MANIFEST_URL,
};

fn selected_vc_ltl_os() -> Option<TargetOs> {
    if cfg!(feature = "win2k") {
        Some(TargetOs::Win2k)
    } else if cfg!(feature = "xp") {
        Some(TargetOs::WindowsXP)
    } else if cfg!(feature = "vista") {
        Some(TargetOs::WindowsVista)
    } else if cfg!(feature = "win7") {
        Some(TargetOs::Windows7)
    } else if cfg!(feature = "win8") {
        Some(TargetOs::Windows8)
    } else if cfg!(feature = "win10_10240") {
        Some(TargetOs::Windows10)
    } else if cfg!(feature = "win10_19041") {
        Some(TargetOs::Windows10_20H1)
    } else if cfg!(feature = "vc_ltl_only") {
        Some(TargetOs::WindowsVista)
    } else {
        None
    }
}

fn selected_yy_thunks_os() -> Option<TargetOs> {
    if cfg!(feature = "win2k") {
        Some(TargetOs::Win2k)
    } else if cfg!(feature = "xp") {
        Some(TargetOs::WindowsXP)
    } else if cfg!(feature = "vista") {
        Some(TargetOs::WindowsVista)
    } else if cfg!(feature = "win7") {
        Some(TargetOs::Windows7)
    } else if cfg!(feature = "win8") {
        Some(TargetOs::Windows8)
    } else if cfg!(feature = "win10_10240") {
        Some(TargetOs::Windows10)
    } else if cfg!(feature = "win10_19041") {
        Some(TargetOs::Windows10_20H1)
    } else {
        None
    }
}

/// This function should be called in `build.rs`.
pub fn thunk() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap();

    if target_os != "windows" || target_env != "msvc" {
        println!("cargo::warning=Skipped! Only Windows(MSVC) is supported!");
        return;
    }

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let arch = match target_arch.as_str() {
        "x86" => TargetArch::Win32,
        "aarch64" => TargetArch::ARM64,
        _ => TargetArch::X64,
    };
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let Some(vc_ltl_os) = selected_vc_ltl_os() else {
        println!("cargo::warning=VC-LTL5 Skipped: Nothing to do!");
        return;
    };

    println!("cargo::rerun-if-env-changed={ENV_VAR_CACHE_DIR}");
    println!("cargo::rerun-if-env-changed={ENV_VAR_MANIFEST_URL}");

    let mut yy_os_for_subsystem = selected_yy_thunks_os();

    thread::scope(|s| {
        s.spawn(|| {
            let component = Component::VcLtl;
            println!("cargo::rerun-if-env-changed={}", component.env_path());
            println!("cargo::rerun-if-env-changed={}", component.env_url());
            println!("cargo::rerun-if-env-changed={}", component.env_version());

            if vc_ltl_os.vc_ltl_lib_path(arch).is_none() {
                println!(
                    "cargo::warning=VC-LTL5 Skipped: Unsupported target {}({})",
                    vc_ltl_os, arch
                );
                return;
            }

            let version = resolve_version(component);
            let vc_ltl = resolve_component(component, &version, Some(&out_dir))
                .unwrap_or_else(|e| panic!("{e}"));
            let vc_ltl_path =
                resolve_component_target_path(component, &version, vc_ltl_os, arch, &vc_ltl)
                    .unwrap_or_else(|e| panic!("{e}"));

            println!("cargo::rustc-link-search={}", vc_ltl_path.to_string_lossy());
            println!("cargo::warning=VC-LTL5 Enabled: {}({})", vc_ltl_os, arch);
        });

        s.spawn(|| {
            if cfg!(feature = "vc_ltl_only") {
                println!("cargo::warning=YY-Thunks Skipped: Nothing to do!!");
                return;
            }

            let Some(yy_os) = yy_os_for_subsystem else {
                println!("cargo::warning=YY-Thunks Skipped: Nothing to do!!");
                return;
            };

            if yy_os.yy_thunks_obj_path(arch).is_none() {
                if yy_os == TargetOs::Win2k && arch != TargetArch::Win32 {
                    println!(
                        "cargo::warning=YY-Thunks Skipped: Windows 2000 is only supported on x86!"
                    );
                } else {
                    println!("cargo::warning=YY-Thunks Skipped: Nothing to do!!");
                }
                return;
            }

            let component = Component::YyThunks;
            println!("cargo::rerun-if-env-changed={}", component.env_path());
            println!("cargo::rerun-if-env-changed={}", component.env_url());
            println!("cargo::rerun-if-env-changed={}", component.env_version());

            let version = resolve_version(component);
            let yy_thunks = resolve_component(component, &version, Some(&out_dir))
                .unwrap_or_else(|e| panic!("{e}"));
            let obj_path =
                resolve_component_target_path(component, &version, yy_os, arch, &yy_thunks)
                    .unwrap_or_else(|e| panic!("{e}"));

            println!("cargo::rustc-link-arg={}", obj_path.to_string_lossy());
            println!("cargo::warning=YY-Thunks Enabled: {}({})", yy_os, arch);
        });
    });

    // Return if is lib mode
    if cfg!(feature = "lib") {
        println!("cargo::warning=Lib Mode Enabled!");
        return;
    }

    // Set subsystem
    if yy_os_for_subsystem.is_none() && cfg!(feature = "vc_ltl_only") {
        yy_os_for_subsystem = Some(vc_ltl_os);
    }
    let os_version = match yy_os_for_subsystem {
        Some(TargetOs::Win2k) if arch == TargetArch::Win32 => ",5.00",
        Some(TargetOs::WindowsXP) => {
            if arch == TargetArch::Win32 {
                ",5.01"
            } else {
                ",5.02"
            }
        }
        _ => "",
    };

    if cfg!(feature = "subsystem_windows") && env::var("PROFILE").unwrap() != "debug" {
        println!("cargo::rustc-link-arg=/SUBSYSTEM:WINDOWS{}", os_version);
        println!("cargo::rustc-link-arg=/ENTRY:mainCRTStartup");
        println!("cargo::warning=Subsystem is set to WINDOWS");
    } else {
        println!("cargo::rustc-link-arg=/SUBSYSTEM:CONSOLE{}", os_version);
    }
}
