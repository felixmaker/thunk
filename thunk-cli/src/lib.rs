use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use anyhow::{anyhow, Result};
use clap::{Args, Parser, Subcommand};
use thunk_core::{
    cache_dir, cached_manifest_path, clean_cache, component_cache_path, fetch_latest_version,
    install_to_dir, list_cached_versions, resolve_component_target_path,
    resolve_component_with_options, resolve_version, update_manifest, validate_version, Component,
    Manifest, ENV_VAR_CACHE_DIR,
};

mod sys;
use sys::*;

const EXAMPLES_HELP: &str = "\
Examples:
  thunk --os xp --arch x86 --release
  cargo thunk --os xp --arch x86 --release
  cargo thunk --os win7 --subsystem windows --release
  cargo thunk --os win10 --lib -- --features foo
  cargo thunk install --update
  cargo thunk install --vc-ltl
  cargo thunk cache update";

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
#[command(
    version,
    args_conflicts_with_subcommands = true,
    after_help = EXAMPLES_HELP
)]
pub struct ThunkCli {
    /// Override global cache directory (same as THUNK_CACHE_DIR)
    #[arg(long, global = true, value_name = "PATH")]
    cache_dir: Option<PathBuf>,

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
    /// Target OS: win2k, xp, vista, win7, win8, win10, 20h1 [default: xp]
    #[arg(short, long, value_name = "OS")]
    os: Option<OS>,
    /// Target arch: x86, x64, arm64 [default: current host arch]
    #[arg(short, long, value_name = "ARCH")]
    arch: Option<Arch>,
    /// Build artifacts in release mode (forwarded to `cargo build --release`)
    #[arg(short, long)]
    release: bool,
    /// Build a shared library (ignores --subsystem)
    #[arg(long)]
    lib: bool,
    /// Linker subsystem: console, windows [default: console]
    #[arg(short, long, value_name = "SUBSYSTEM")]
    subsystem: Option<Subsystem>,
    /// Enable VC-LTL5 only (skip YY-Thunks)
    #[arg(long)]
    vc_ltl_only: bool,
    /// Override VC-LTL5 version (same as VC_LTL_DOWNLOAD_VERSION)
    #[arg(long, value_name = "VERSION")]
    vc_ltl_version: Option<String>,
    /// Override YY-Thunks version (same as YY_THUNKS_DOWNLOAD_VERSION)
    #[arg(long, value_name = "VERSION")]
    yy_thunks_version: Option<String>,
    /// Override Cargo target directory [default: ./target/win<os>_build]
    #[arg(long, value_name = "PATH")]
    target_dir: Option<PathBuf>,
    /// Do not download missing components; require local cache or env vars
    #[arg(long)]
    offline: bool,
    /// Print resolved paths, flags, and cargo command without building
    #[arg(long)]
    dry_run: bool,
    /// Suppress thunk informational output (still prints errors and cargo output)
    #[arg(short, long)]
    quiet: bool,
    /// Extra arguments passed to `cargo build`
    #[arg(last = true, value_name = "CARGO_ARGS")]
    cargo_args: Vec<String>,
}

#[derive(Debug, Args)]
pub struct InstallArgs {
    /// VC-LTL5 version to install [default when flag is present: latest from manifest.json]
    #[arg(
        long,
        value_name = "VERSION",
        num_args = 0..=1,
        default_missing_value = "latest"
    )]
    vc_ltl: Option<String>,
    /// YY-Thunks version to install [default when flag is present: latest from manifest.json]
    #[arg(
        long,
        value_name = "VERSION",
        num_args = 0..=1,
        default_missing_value = "latest"
    )]
    yy_thunks: Option<String>,
    /// Fetch the latest verified manifest.json from remote before installing
    #[arg(long)]
    update: bool,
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
        if let Some(dir) = self.cache_dir {
            // Safe here because run() executes before any worker threads are spawned.
            env::set_var(ENV_VAR_CACHE_DIR, dir);
        }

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
    if args.update {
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
    }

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
        let os = self.os.unwrap_or(OS::WindowsXP);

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
        if !self.vc_ltl_only && os.yy_thunks_obj_path(arch).is_none() {
            return Err(anyhow!("Unsupported YY-Thunks target: {os} ({arch})"));
        }
        let os_version = os
            .subsystem_os_version(arch)
            .ok_or_else(|| anyhow!("Failed to get subsystem OS version for {os} ({arch})"))?;

        let vc_ltl_version = self
            .vc_ltl_version
            .unwrap_or_else(|| resolve_version(Component::VcLtl));
        let yy_thunks_version = self
            .yy_thunks_version
            .unwrap_or_else(|| resolve_version(Component::YyThunks));
        validate_version(&vc_ltl_version).map_err(|e| anyhow!("{e}"))?;
        if !self.vc_ltl_only {
            validate_version(&yy_thunks_version).map_err(|e| anyhow!("{e}"))?;
        }

        let offline = self.offline;
        let vc_ltl_only = self.vc_ltl_only;
        let (vc_ltl_res, thunks_res) = thread::scope(|s| {
            let h1 = s.spawn(|| {
                resolve_component_with_options(Component::VcLtl, &vc_ltl_version, None, offline)
            });
            let h2 = if vc_ltl_only {
                None
            } else {
                Some(s.spawn(|| {
                    resolve_component_with_options(
                        Component::YyThunks,
                        &yy_thunks_version,
                        None,
                        offline,
                    )
                }))
            };
            let r1 = h1.join().unwrap();
            let r2 = h2.map(|h| h.join().unwrap());
            (r1, r2)
        });

        let vc_ltl_root = vc_ltl_res.map_err(|e| anyhow!("{e}"))?;
        let vc_ltl =
            resolve_component_target_path(Component::VcLtl, &vc_ltl_version, os, arch, &vc_ltl_root)
                .map_err(|e| anyhow!("{e}"))?;

        let thunks = if let Some(res) = thunks_res {
            let thunks_root = res.map_err(|e| anyhow!("{e}"))?;
            Some(
                resolve_component_target_path(
                    Component::YyThunks,
                    &yy_thunks_version,
                    os,
                    arch,
                    &thunks_root,
                )
                .map_err(|e| anyhow!("{e}"))?,
            )
        } else {
            None
        };

        let is_lib = get_is_lib_from_args(self.cargo_args.as_slice()) || self.lib;
        if is_lib && self.subsystem.is_some() && !self.quiet {
            eprintln!("Warning: --subsystem is ignored when building a library (--lib).");
        }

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

        if let Some(ref obj_path) = thunks {
            rust_flags.push(format!("-Clink-args={}", obj_path.to_string_lossy()));
        }

        let mut cargo_args = vec!["build".to_owned()];

        if self.release && !self.cargo_args.iter().any(|a| a == "--release" || a == "-r") {
            cargo_args.push("--release".to_owned());
        }

        let has_user_target_dir = get_has_target_dir_from_args(self.cargo_args.as_slice());
        let effective_target_dir = if let Some(dir) = self.target_dir {
            let s = dir.to_string_lossy().into_owned();
            if !has_user_target_dir {
                cargo_args.extend(["--target-dir".to_owned(), s.clone()]);
            }
            Some(s)
        } else if has_user_target_dir {
            None
        } else {
            let default_dir = format!("./target/win{}_build", os.to_string().to_ascii_lowercase());
            cargo_args.extend(["--target-dir".to_owned(), default_dir.clone()]);
            Some(default_dir)
        };

        cargo_args.extend(self.cargo_args);

        Ok(Thunk {
            rust_flags,
            cargo_args,
            os,
            arch,
            target_dir: effective_target_dir,
            vc_ltl_path: vc_ltl,
            yy_thunks_path: thunks,
            dry_run: self.dry_run,
            quiet: self.quiet,
        })
    }
}

#[derive(Debug)]
pub struct Thunk {
    rust_flags: Vec<String>,
    cargo_args: Vec<String>,
    os: OS,
    arch: Arch,
    target_dir: Option<String>,
    vc_ltl_path: PathBuf,
    yy_thunks_path: Option<PathBuf>,
    dry_run: bool,
    quiet: bool,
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

        if !self.quiet || self.dry_run {
            println!(
                "Start to build for Windows {}({}) using VC-LTL{} : ",
                self.os,
                self.arch,
                if self.yy_thunks_path.is_some() {
                    " and YY-Thunks"
                } else {
                    " only"
                }
            );
            println!(" * VC-LTL5 = {}", self.vc_ltl_path.display());
            if let Some(ref obj) = self.yy_thunks_path {
                println!(" * YY-Thunks = {}", obj.display());
            } else {
                println!(" * YY-Thunks = (skipped)");
            }
            println!(" * CARGO_ENCODED_RUSTFLAGS = {}", flags.join(" "));
            println!(" * Command = cargo {}", cargo_args.join(" "));
        }

        if self.dry_run {
            println!("Dry run: cargo build was not executed.");
            return Ok(());
        }

        if !self.quiet {
            println!("Cargo Output:");
        }

        let status = Command::new("cargo")
            .env("CARGO_ENCODED_RUSTFLAGS", encoded_flags)
            .args(cargo_args)
            .status()?;

        if !status.success() {
            return Err(anyhow!("cargo build failed with status: {status}"));
        }

        if !self.quiet {
            if let Some(target_dir) = self.target_dir {
                println!("You can find the builds in target directory: {target_dir}");
            }
        }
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

    #[test]
    fn test_cli_parses_release_and_install_optional_values() {
        let cli = ThunkCli::parse_from(["thunk", "--os", "xp", "--arch", "x86", "--release"]);
        assert!(cli.command.is_none());
        assert!(cli.build_args.release);

        let cli = ThunkCli::parse_from(["thunk", "install", "--vc-ltl", "--update"]);
        match cli.command {
            Some(Commands::Install(args)) => {
                assert_eq!(args.vc_ltl.as_deref(), Some("latest"));
                assert!(args.yy_thunks.is_none());
                assert!(args.update);
            }
            _ => panic!("Expected Install command"),
        }

        let cli = ThunkCli::parse_from(["thunk", "install", "--vc-ltl", "5.3.1"]);
        match cli.command {
            Some(Commands::Install(args)) => {
                assert_eq!(args.vc_ltl.as_deref(), Some("5.3.1"));
            }
            _ => panic!("Expected Install command"),
        }
    }
}
