use std::env;
use std::process::Command;

use anyhow::{anyhow, Result};
use clap::{Args, Parser, Subcommand};
use thunk_core::{
    cache_dir, clean_cache, component_cache_path, fetch_latest_version, install_to_dir,
    list_cached_versions, resolve_component, resolve_version, Component,
};

mod sys;
use sys::*;

/// Use Thunk to build your Rust program that runs on old Windows platforms.
#[derive(Debug, Parser)]
#[command(args_conflicts_with_subcommands = true)]
pub struct ThunkCli {
    #[command(subcommand)]
    command: Option<Commands>,

    #[command(flatten)]
    build_args: ThunkBuilder,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Build a Rust project for an older Windows target
    Build(ThunkBuilder),
    /// Download VC-LTL5 and YY-Thunks into the global cache
    Install(InstallArgs),
    /// Manage cached VC-LTL5 and YY-Thunks versions
    Cache(CacheArgs),
}

#[derive(Debug, Args)]
pub struct ThunkBuilder {
    /// Operating system: win2k, xp, vista, win7, win8, win10, 20h1 (default: win7)
    #[arg(short, long, value_name = "OS")]
    os: Option<OS>,
    /// Operating system arch: x86, x64, arm64 (default: current os arch)
    #[arg(short, long)]
    arch: Option<Arch>,
    /// To build a shared library
    #[arg(long)]
    lib: bool,
    /// Link arg: console, windows (default: console)
    #[arg(short, long)]
    subsystem: Option<Subsystem>,
    /// Args pass to cargo: cargo build <CARGO_ARGS>
    #[arg(last = true, value_name = "CARGO_ARGS")]
    cargo_args: Vec<String>,
}

#[derive(Debug, Args)]
pub struct InstallArgs {
    /// VC-LTL5 version to install (e.g. 5.3.1 or "latest")
    #[arg(long, value_name = "VERSION")]
    vc_ltl: Option<String>,
    /// YY-Thunks version to install (e.g. 1.1.9 or "latest")
    #[arg(long, value_name = "VERSION")]
    yy_thunks: Option<String>,
    /// Re-download and overwrite existing cached version
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
pub struct CacheArgs {
    #[command(subcommand)]
    action: Option<CacheAction>,
}

#[derive(Debug, Subcommand)]
pub enum CacheAction {
    /// List cached VC-LTL5 and YY-Thunks versions
    List,
    /// Print the global cache directory path
    Path,
    /// Remove cached components
    Clean {
        /// Clean only VC-LTL5 cache
        #[arg(long)]
        vc_ltl: bool,
        /// Clean only YY-Thunks cache
        #[arg(long)]
        yy_thunks: bool,
    },
}

impl ThunkCli {
    pub fn run(self) -> Result<()> {
        match self.command {
            Some(Commands::Build(builder)) => builder.build()?.run(),
            Some(Commands::Install(args)) => run_install(args),
            Some(Commands::Cache(args)) => run_cache(args),
            None => self.build_args.build()?.run(),
        }
    }
}

fn resolve_install_version(component: Component, requested: &str) -> Result<String> {
    if requested.eq_ignore_ascii_case("latest") {
        println!("Querying latest release for {component}...");
        let version = fetch_latest_version(component).map_err(|e| anyhow!("{e}"))?;
        println!("Latest {component} version: {version}");
        Ok(version)
    } else {
        Ok(thunk_core::normalize_version(requested))
    }
}

fn run_install(args: InstallArgs) -> Result<()> {
    let install_both = args.vc_ltl.is_none() && args.yy_thunks.is_none();

    if install_both || args.vc_ltl.is_some() {
        let component = Component::VcLtl;
        let requested = args
            .vc_ltl
            .unwrap_or_else(|| resolve_version(component));
        let version = resolve_install_version(component, &requested)?;
        let target_dir = component_cache_path(component, &version)
            .ok_or_else(|| anyhow!("Could not determine cache directory. Set THUNK_CACHE_DIR."))?;
        let url_override = env::var(component.env_url()).ok().filter(|u| !u.is_empty());

        println!("Installing {component} {version} -> {}", target_dir.display());
        install_to_dir(
            component,
            &version,
            url_override.as_deref(),
            &target_dir,
            args.force,
        )
        .map_err(|e| anyhow!("{e}"))?;
        println!("Installed {component} {version}");
    }

    if install_both || args.yy_thunks.is_some() {
        let component = Component::YyThunks;
        let requested = args
            .yy_thunks
            .unwrap_or_else(|| resolve_version(component));
        let version = resolve_install_version(component, &requested)?;
        let target_dir = component_cache_path(component, &version)
            .ok_or_else(|| anyhow!("Could not determine cache directory. Set THUNK_CACHE_DIR."))?;
        let url_override = env::var(component.env_url()).ok().filter(|u| !u.is_empty());

        println!("Installing {component} {version} -> {}", target_dir.display());
        install_to_dir(
            component,
            &version,
            url_override.as_deref(),
            &target_dir,
            args.force,
        )
        .map_err(|e| anyhow!("{e}"))?;
        println!("Installed {component} {version}");
    }

    Ok(())
}

fn run_cache(args: CacheArgs) -> Result<()> {
    match args.action.unwrap_or(CacheAction::List) {
        CacheAction::Path => {
            let dir = cache_dir()
                .ok_or_else(|| anyhow!("Could not determine cache directory. Set THUNK_CACHE_DIR."))?;
            println!("{}", dir.display());
            Ok(())
        }
        CacheAction::List => {
            let dir = cache_dir()
                .ok_or_else(|| anyhow!("Could not determine cache directory. Set THUNK_CACHE_DIR."))?;
            println!("Cache directory: {}", dir.display());
            for component in [Component::VcLtl, Component::YyThunks] {
                let versions = list_cached_versions(component).map_err(|e| anyhow!("{e}"))?;
                if versions.is_empty() {
                    println!("  {component}: (none)");
                } else {
                    println!("  {component}:");
                    for (version, path) in versions {
                        println!("    - {version} ({})", path.display());
                    }
                }
            }
            Ok(())
        }
        CacheAction::Clean { vc_ltl, yy_thunks } => {
            if !vc_ltl && !yy_thunks {
                if let Some(removed) = clean_cache(None).map_err(|e| anyhow!("{e}"))? {
                    println!("Removed {}", removed.display());
                } else {
                    println!("Cache is already empty.");
                }
                return Ok(());
            }
            if vc_ltl {
                if let Some(removed) =
                    clean_cache(Some(Component::VcLtl)).map_err(|e| anyhow!("{e}"))?
                {
                    println!("Removed {}", removed.display());
                } else {
                    println!("VC-LTL5 cache is already empty.");
                }
            }
            if yy_thunks {
                if let Some(removed) =
                    clean_cache(Some(Component::YyThunks)).map_err(|e| anyhow!("{e}"))?
                {
                    println!("Removed {}", removed.display());
                } else {
                    println!("YY-Thunks cache is already empty.");
                }
            }
            Ok(())
        }
    }
}

impl ThunkBuilder {
    pub fn build(mut self) -> Result<Thunk> {
        let os = self.os.unwrap_or(OS::Windows7);

        let arch = if let Ok(arch_from_args) = get_arch_from_args(self.cargo_args.as_slice()) {
            arch_from_args
        } else {
            let un_arch = self.arch.unwrap_or(get_default_arch()?);
            let target = un_arch.rust_target().to_owned();
            self.cargo_args.extend(["--target".to_owned(), target]);
            un_arch
        };

        let vc_ltl_version = resolve_version(Component::VcLtl);
        let mut vc_ltl = resolve_component(Component::VcLtl, &vc_ltl_version, None)
            .map_err(|e| anyhow!("{e}"))?;

        let os_lib = os
            .vc_ltl_lib_path(arch)
            .ok_or_else(|| anyhow!("Unsupported VC-LTL5 target: {os} ({arch})"))?;
        vc_ltl.push(os_lib);

        let os_version = os
            .subsystem_os_version(arch)
            .ok_or_else(|| anyhow!("Failed to get subsystem OS version for {os} ({arch})"))?;

        let is_lib = get_is_lib_from_args(self.cargo_args.as_slice()) || self.lib;

        let subsystem = if is_lib {
            None
        } else {
            Some(self.subsystem.unwrap_or(Subsystem::Console))
        };

        let subsystem_args =
            subsystem.map(|x| format!("-Clink-args=/SUBSYSTEM:{},{}", x, os_version));

        let mut rust_flags = vec!["-L".into(), format!("{}", vc_ltl.to_string_lossy())];

        if let Some(args) = subsystem_args {
            rust_flags.push(args);

            if let Some(Subsystem::Windows) = subsystem {
                rust_flags.push("-Clink-args=/ENTRY:mainCRTStartup".into());
            }
        }

        let yy_thunks_version = resolve_version(Component::YyThunks);
        let mut thunks = resolve_component(Component::YyThunks, &yy_thunks_version, None)
            .map_err(|e| anyhow!("{e}"))?;

        let os_obj = os
            .yy_thunks_obj_path(arch)
            .ok_or_else(|| anyhow!("Unsupported YY-Thunks target: {os} ({arch})"))?;
        thunks.push(os_obj);
        rust_flags.push(format!("-Clink-args={}", thunks.to_string_lossy()));

        let target_dir = format!("./target/win{}_build", os.to_string().to_ascii_lowercase());

        let mut cargo_args = vec![
            "build".to_owned(),
            "--target-dir".to_owned(),
            target_dir.clone(),
        ];
        cargo_args.extend(self.cargo_args);

        Ok(Thunk {
            rust_flags,
            cargo_args,
            os,
            arch,
            target_dir,
        })
    }
}

#[derive(Debug)]
pub struct Thunk {
    rust_flags: Vec<String>,
    cargo_args: Vec<String>,
    os: OS,
    arch: Arch,
    target_dir: String,
}

impl Thunk {
    pub fn run(self) -> Result<()> {
        let env_key = self.arch.cargo_target_rustflags_env();
        let existing = env::var(&env_key).unwrap_or_default();
        let rust_flags = if existing.trim().is_empty() {
            self.rust_flags.join(" ")
        } else {
            format!("{} {}", existing.trim(), self.rust_flags.join(" "))
        };
        let cargo_args = self.cargo_args;

        println!(
            "Start to build for Windows {}({}) using VC-LTL and YY-Thunks: ",
            self.os, self.arch,
        );
        println!(" * {env_key} = {rust_flags}");
        println!(" * Command = cargo {}", cargo_args.join(" "));
        println!("Cargo Output:");

        let status = Command::new("cargo")
            .env(&env_key, rust_flags)
            .args(cargo_args)
            .status()?;

        if !status.success() {
            return Err(anyhow!("cargo build failed with status: {status}"));
        }

        println!(
            "You can find the builds in target directory: {}",
            self.target_dir
        );
        Ok(())
    }
}
