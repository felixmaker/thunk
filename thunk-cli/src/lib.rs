use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;
use std::thread;

use anyhow::{anyhow, Result};
use clap::{Args, Parser, Subcommand};
use thunk_core::{
    cache_dir, cached_manifest_path, clean_cache, component_cache_path, fetch_latest_version,
    install_to_dir, list_cached_versions, resolve_component, resolve_component_target_path,
    resolve_version, update_manifest, validate_version, Component, Manifest,
};

mod sys;
use sys::*;

/// Normalizes CLI arguments so the binary works both as `thunk ...` and as a Cargo subcommand
/// (`cargo thunk ...`, which invokes `cargo-thunk thunk ...`).
pub fn normalize_args(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut iter = args.into_iter();
    let mut out = Vec::new();
    if let Some(bin) = iter.next() {
        let is_cargo_subcommand = Path::new(&bin)
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s == "cargo-thunk");
        out.push(bin);
        if let Some(first) = iter.next() {
            if !(is_cargo_subcommand && first == "thunk") {
                out.push(first);
            }
        }
    }
    out.extend(iter);
    out
}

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
    /// Manage cached VC-LTL5, YY-Thunks versions, and manifest.json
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
    /// VC-LTL5 version to install (e.g. 5.3.1 or "latest" from manifest.json)
    #[arg(long, value_name = "VERSION")]
    vc_ltl: Option<String>,
    /// YY-Thunks version to install (e.g. 1.1.9 or "latest" from manifest.json)
    #[arg(long, value_name = "VERSION")]
    yy_thunks: Option<String>,
    /// Query upstream GitHub Releases API directly for "latest" instead of using manifest.json
    #[arg(long)]
    unverified: bool,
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
    /// Fetch the latest verified manifest.json from remote
    Update,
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

fn resolve_install_version(
    component: Component,
    requested: &str,
    unverified: bool,
    manifest: &Manifest,
) -> Result<String> {
    let version = if requested.eq_ignore_ascii_case("latest") {
        if unverified {
            println!("Querying upstream GitHub Releases API (unverified) for {component}...");
            let version = fetch_latest_version(component).map_err(|e| anyhow!("{e}"))?;
            println!("Upstream latest {component} version: {version}");
            version
        } else {
            let version = manifest.latest_version(component).to_string();
            println!("Latest verified {component} version from manifest.json: {version}");
            version
        }
    } else {
        thunk_core::normalize_version(requested)
    };
    validate_version(&version).map_err(|e| anyhow!("{e}"))?;
    Ok(version)
}

fn run_install(args: InstallArgs) -> Result<()> {
    let manifest = Manifest::load_local_or_builtin();
    let install_both = args.vc_ltl.is_none() && args.yy_thunks.is_none();
    let targets = [
        (Component::VcLtl, args.vc_ltl),
        (Component::YyThunks, args.yy_thunks),
    ];

    for (component, requested_opt) in targets {
        if !install_both && requested_opt.is_none() {
            continue;
        }
        let requested = requested_opt.unwrap_or_else(|| resolve_version(component));
        let version = resolve_install_version(component, &requested, args.unverified, &manifest)?;
        let target_dir = component_cache_path(component, &version)
            .ok_or_else(|| anyhow!("Could not determine cache directory. Set THUNK_CACHE_DIR."))?;
        let url_override = env::var(component.env_url()).ok().filter(|u| !u.is_empty());

        println!(
            "Installing {component} {version} -> {}",
            target_dir.display()
        );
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
            let dir = cache_dir().ok_or_else(|| {
                anyhow!("Could not determine cache directory. Set THUNK_CACHE_DIR.")
            })?;
            println!("{}", dir.display());
            Ok(())
        }
        CacheAction::Update => {
            let (path, manifest) = update_manifest().map_err(|e| anyhow!("{e}"))?;
            println!("Updated manifest.json -> {}", path.display());
            println!(
                "  VC-LTL5 latest verified: {}",
                manifest.latest_version(Component::VcLtl)
            );
            println!(
                "  YY-Thunks latest verified: {}",
                manifest.latest_version(Component::YyThunks)
            );
            Ok(())
        }
        CacheAction::List => {
            let dir = cache_dir().ok_or_else(|| {
                anyhow!("Could not determine cache directory. Set THUNK_CACHE_DIR.")
            })?;
            println!("Cache directory: {}", dir.display());
            let manifest = Manifest::load_local_or_builtin();
            let manifest_source = cached_manifest_path()
                .filter(|p| p.exists())
                .map(|p| format!("{}", p.display()))
                .unwrap_or_else(|| "built-in".to_string());
            println!("Manifest: {manifest_source}");
            for component in [Component::VcLtl, Component::YyThunks] {
                let latest = manifest.latest_version(component);
                let versions = list_cached_versions(component).map_err(|e| anyhow!("{e}"))?;
                if versions.is_empty() {
                    println!("  {component} (latest verified: {latest}): (none)");
                } else {
                    println!("  {component} (latest verified: {latest}):");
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
            for (flag, component) in [
                (vc_ltl, Component::VcLtl),
                (yy_thunks, Component::YyThunks),
            ] {
                if flag {
                    if let Some(removed) = clean_cache(Some(component)).map_err(|e| anyhow!("{e}"))?
                    {
                        println!("Removed {}", removed.display());
                    } else {
                        println!("{component} cache is already empty.");
                    }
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
            let un_arch = match self.arch {
                Some(a) => a,
                None => get_default_arch()?,
            };
            let target = un_arch.rust_target().to_owned();
            self.cargo_args.extend(["--target".to_owned(), target]);
            un_arch
        };

        // Validate target compatibility before downloading any components.
        if os.vc_ltl_lib_path(arch).is_none() {
            return Err(anyhow!("Unsupported VC-LTL5 target: {os} ({arch})"));
        }
        if os.yy_thunks_obj_path(arch).is_none() {
            return Err(anyhow!("Unsupported YY-Thunks target: {os} ({arch})"));
        }
        let os_version = os
            .subsystem_os_version(arch)
            .ok_or_else(|| anyhow!("Failed to get subsystem OS version for {os} ({arch})"))?;

        let vc_ltl_version = resolve_version(Component::VcLtl);
        let yy_thunks_version = resolve_version(Component::YyThunks);

        let (vc_ltl_res, thunks_res) = thread::scope(|s| {
            let h1 = s.spawn(|| resolve_component(Component::VcLtl, &vc_ltl_version, None));
            let h2 = s.spawn(|| resolve_component(Component::YyThunks, &yy_thunks_version, None));
            (h1.join().unwrap(), h2.join().unwrap())
        });

        let vc_ltl_root = vc_ltl_res.map_err(|e| anyhow!("{e}"))?;
        let vc_ltl =
            resolve_component_target_path(Component::VcLtl, &vc_ltl_version, os, arch, &vc_ltl_root)
                .map_err(|e| anyhow!("{e}"))?;

        let thunks_root = thunks_res.map_err(|e| anyhow!("{e}"))?;
        let thunks = resolve_component_target_path(
            Component::YyThunks,
            &yy_thunks_version,
            os,
            arch,
            &thunks_root,
        )
        .map_err(|e| anyhow!("{e}"))?;

        let is_lib = get_is_lib_from_args(self.cargo_args.as_slice()) || self.lib;

        let subsystem = if is_lib {
            None
        } else {
            Some(self.subsystem.unwrap_or(Subsystem::Console))
        };

        let mut rust_flags = vec!["-L".into(), format!("{}", vc_ltl.to_string_lossy())];

        if let Some(sub) = subsystem {
            rust_flags.push(format!("-Clink-args=/SUBSYSTEM:{},{}", sub, os_version));
            if let Subsystem::Windows = sub {
                rust_flags.push("-Clink-args=/ENTRY:mainCRTStartup".into());
            }
        }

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
        // Use CARGO_ENCODED_RUSTFLAGS (ASCII Unit Separator `\x1f`) so paths containing spaces
        // (e.g. `C:\Users\John Doe\AppData\Local\thunk\...`) are preserved as single arguments.
        // Because `--target` is always passed in `cargo_args`, Cargo does not apply these flags to
        // host build scripts or proc-macros.
        let mut flags: Vec<String> = Vec::new();
        if let Ok(encoded) = env::var("CARGO_ENCODED_RUSTFLAGS") {
            if !encoded.is_empty() {
                flags.extend(encoded.split('\x1f').map(str::to_string));
            }
        } else {
            let target_key = self.arch.cargo_target_rustflags_env();
            if let Ok(existing) = env::var(&target_key) {
                flags.extend(existing.split_whitespace().map(str::to_string));
            }
        }
        flags.extend(self.rust_flags);

        let encoded_flags = flags.join("\x1f");
        let cargo_args = self.cargo_args;

        println!(
            "Start to build for Windows {}({}) using VC-LTL and YY-Thunks: ",
            self.os, self.arch,
        );
        println!(" * CARGO_ENCODED_RUSTFLAGS = {}", flags.join(" "));
        println!(" * Command = cargo {}", cargo_args.join(" "));
        println!("Cargo Output:");

        let status = Command::new("cargo")
            .env("CARGO_ENCODED_RUSTFLAGS", encoded_flags)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn os_args(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn test_normalize_args_cargo_subcommand() {
        assert_eq!(
            normalize_args(os_args(&["cargo-thunk", "thunk", "--os", "xp"])),
            os_args(&["cargo-thunk", "--os", "xp"])
        );
        assert_eq!(
            normalize_args(os_args(&[
                "/usr/local/bin/cargo-thunk.exe",
                "thunk",
                "cache",
                "update"
            ])),
            os_args(&["/usr/local/bin/cargo-thunk.exe", "cache", "update"])
        );
        assert_eq!(
            normalize_args(os_args(&["cargo-thunk", "install"])),
            os_args(&["cargo-thunk", "install"])
        );
        assert_eq!(
            normalize_args(os_args(&["thunk", "--os", "xp"])),
            os_args(&["thunk", "--os", "xp"])
        );
    }
}
