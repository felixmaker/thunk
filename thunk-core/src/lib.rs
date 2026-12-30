use std::env;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(feature = "native-download")]
mod native;

#[cfg(all(feature = "external-download", not(feature = "native-download")))]
mod external;

#[cfg(feature = "native-download")]
use native::download_and_extract;

#[cfg(all(feature = "external-download", not(feature = "native-download")))]
use external::download_and_extract;

#[cfg(not(any(feature = "native-download", feature = "external-download")))]
fn download_and_extract(
    _url: &str,
    _out_dir: &Path,
    _unpack_dir: &Path,
    _compressed_type: CompressedType,
) -> Result<(), String> {
    Err(
        "No download backend enabled! Enable either 'native-download' or 'external-download', or set VC_LTL/YY_THUNKS."
            .to_string(),
    )
}

pub const VC_LTL_DEFAULT_VERSION: &str = "5.3.1";
pub const YY_THUNKS_DEFAULT_VERSION: &str = "1.1.9";

pub const ENV_VAR_VC_LTL: &str = "VC_LTL";
pub const ENV_VAR_YY_THUNKS: &str = "YY_THUNKS";
pub const ENV_VAR_VC_LTL_URL: &str = "VC_LTL_URL";
pub const ENV_VAR_YY_THUNKS_URL: &str = "YY_THUNKS_URL";
pub const ENV_VAR_VC_LTL_VERSION: &str = "VC_LTL_DOWNLOAD_VERSION";
pub const ENV_VAR_YY_THUNKS_VERSION: &str = "YY_THUNKS_DOWNLOAD_VERSION";
pub const ENV_VAR_CACHE_DIR: &str = "THUNK_CACHE_DIR";

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressedType {
    SevenZip,
    Zip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Component {
    VcLtl,
    YyThunks,
}

impl Component {
    pub fn env_path(self) -> &'static str {
        match self {
            Component::VcLtl => ENV_VAR_VC_LTL,
            Component::YyThunks => ENV_VAR_YY_THUNKS,
        }
    }

    pub fn env_url(self) -> &'static str {
        match self {
            Component::VcLtl => ENV_VAR_VC_LTL_URL,
            Component::YyThunks => ENV_VAR_YY_THUNKS_URL,
        }
    }

    pub fn env_version(self) -> &'static str {
        match self {
            Component::VcLtl => ENV_VAR_VC_LTL_VERSION,
            Component::YyThunks => ENV_VAR_YY_THUNKS_VERSION,
        }
    }

    pub fn default_version(self) -> &'static str {
        match self {
            Component::VcLtl => VC_LTL_DEFAULT_VERSION,
            Component::YyThunks => YY_THUNKS_DEFAULT_VERSION,
        }
    }

    pub fn cache_subdir(self) -> &'static str {
        match self {
            Component::VcLtl => "vc-ltl",
            Component::YyThunks => "yy-thunks",
        }
    }

    pub fn unpack_name(self, version: &str) -> String {
        match self {
            Component::VcLtl => format!("VC-LTL-{}", version),
            Component::YyThunks => format!("YY-Thunks-{}", version),
        }
    }

    pub fn download_url(self, version: &str) -> String {
        match self {
            Component::VcLtl => format!(
                "https://github.com/Chuyu-Team/VC-LTL5/releases/download/v{}/VC-LTL-Binary.7z",
                version
            ),
            Component::YyThunks => format!(
                "https://github.com/Chuyu-Team/YY-Thunks/releases/download/v{}/YY-Thunks-Objs.zip",
                version
            ),
        }
    }

    pub fn latest_release_api_url(self) -> &'static str {
        match self {
            Component::VcLtl => "https://api.github.com/repos/Chuyu-Team/VC-LTL5/releases/latest",
            Component::YyThunks => {
                "https://api.github.com/repos/Chuyu-Team/YY-Thunks/releases/latest"
            }
        }
    }

    pub fn compressed_type(self) -> CompressedType {
        match self {
            Component::VcLtl => CompressedType::SevenZip,
            Component::YyThunks => CompressedType::Zip,
        }
    }
}

impl fmt::Display for Component {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Component::VcLtl => write!(f, "VC-LTL5"),
            Component::YyThunks => write!(f, "YY-Thunks"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetOs {
    Win2k,
    WindowsXP,
    WindowsVista,
    Windows7,
    Windows8,
    Windows10,
    Windows10_20H1,
}

impl TargetOs {
    pub fn vc_ltl_lib_path(self, arch: TargetArch) -> Option<PathBuf> {
        match (self, arch) {
            (TargetOs::Win2k | TargetOs::WindowsXP, TargetArch::Win32) => {
                Some("TargetPlatform/5.1.2600.0/lib/Win32")
            }
            (TargetOs::Win2k | TargetOs::WindowsXP, TargetArch::X64) => {
                Some("TargetPlatform/5.2.3790.0/lib/x64")
            }
            (TargetOs::WindowsVista | TargetOs::Windows7, TargetArch::Win32) => {
                Some("TargetPlatform/6.0.6000.0/lib/Win32")
            }
            (TargetOs::WindowsVista | TargetOs::Windows7, TargetArch::X64) => {
                Some("TargetPlatform/6.0.6000.0/lib/x64")
            }
            (TargetOs::Windows8, TargetArch::Win32) => Some("TargetPlatform/6.2.9200.0/lib/Win32"),
            (TargetOs::Windows8, TargetArch::X64) => Some("TargetPlatform/6.2.9200.0/lib/x64"),
            (TargetOs::Windows10, TargetArch::Win32) => {
                Some("TargetPlatform/10.0.10240.0/lib/Win32")
            }
            (TargetOs::Windows10, TargetArch::X64) => Some("TargetPlatform/10.0.10240.0/lib/x64"),
            (TargetOs::Windows10, TargetArch::ARM64) => {
                Some("TargetPlatform/10.0.10240.0/lib/ARM64")
            }
            (TargetOs::Windows10_20H1, TargetArch::Win32) => {
                Some("TargetPlatform/10.0.19041.0/lib/Win32")
            }
            (TargetOs::Windows10_20H1, TargetArch::X64) => {
                Some("TargetPlatform/10.0.19041.0/lib/x64")
            }
            (TargetOs::Windows10_20H1, TargetArch::ARM64) => {
                Some("TargetPlatform/10.0.19041.0/lib/ARM64")
            }
            _ => None,
        }
        .map(PathBuf::from)
    }

    pub fn yy_thunks_obj_path(self, arch: TargetArch) -> Option<PathBuf> {
        match (self, arch) {
            (TargetOs::Win2k, TargetArch::Win32) => Some("objs/x86/YY_Thunks_for_Win2K.obj"),
            (TargetOs::WindowsXP, TargetArch::Win32) => Some("objs/x86/YY_Thunks_for_WinXP.obj"),
            (TargetOs::WindowsXP, TargetArch::X64) => Some("objs/x64/YY_Thunks_for_WinXP.obj"),
            (TargetOs::WindowsVista, TargetArch::Win32) => Some("objs/x86/YY_Thunks_for_Vista.obj"),
            (TargetOs::WindowsVista, TargetArch::X64) => Some("objs/x64/YY_Thunks_for_Vista.obj"),
            (TargetOs::Windows7, TargetArch::Win32) => Some("objs/x86/YY_Thunks_for_Win7.obj"),
            (TargetOs::Windows7, TargetArch::X64) => Some("objs/x64/YY_Thunks_for_Win7.obj"),
            (TargetOs::Windows8, TargetArch::Win32) => Some("objs/x86/YY_Thunks_for_Win8.obj"),
            (TargetOs::Windows8, TargetArch::X64) => Some("objs/x64/YY_Thunks_for_Win8.obj"),
            (TargetOs::Windows10, TargetArch::Win32) => {
                Some("objs/x86/YY_Thunks_for_Win10.0.10240.obj")
            }
            (TargetOs::Windows10, TargetArch::X64) => {
                Some("objs/x64/YY_Thunks_for_Win10.0.10240.obj")
            }
            (TargetOs::Windows10_20H1, TargetArch::Win32) => {
                Some("objs/x86/YY_Thunks_for_Win10.0.19041.obj")
            }
            (TargetOs::Windows10_20H1, TargetArch::X64) => {
                Some("objs/x64/YY_Thunks_for_Win10.0.19041.obj")
            }
            _ => None,
        }
        .map(PathBuf::from)
    }

    pub fn subsystem_os_version(self, arch: TargetArch) -> Option<&'static str> {
        match (self, arch) {
            (TargetOs::Win2k, TargetArch::Win32) => Some("5.00"),
            (TargetOs::WindowsXP, TargetArch::Win32) => Some("5.01"),
            (TargetOs::WindowsXP, TargetArch::X64) => Some("5.02"),
            (TargetOs::WindowsVista, _) => Some("6.00"),
            (TargetOs::Windows7, _) => Some("6.01"),
            (TargetOs::Windows8, _) => Some("6.02"),
            (TargetOs::Windows10, _) => Some("10.0"),
            (TargetOs::Windows10_20H1, _) => Some("10.0"),
            _ => None,
        }
    }
}

impl FromStr for TargetOs {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.to_lowercase().as_str() {
            "windows 2000" | "win2k" | "2000" | "2k" | "5.0" => Ok(TargetOs::Win2k),
            "windows xp" | "winxp" | "xp" | "5.1" | "5.2" | "2600" | "3790" | "2003" => {
                Ok(TargetOs::WindowsXP)
            }
            "windows vista" | "winvista" | "vista" | "6.0" | "6000" | "2008" => {
                Ok(TargetOs::WindowsVista)
            }
            "windows 7" | "win7" | "7" | "6.1" | "7600" | "2008r2" => Ok(TargetOs::Windows7),
            "windows 8" | "win8" | "8" | "6.2" | "9200" | "2012" => Ok(TargetOs::Windows8),
            "windows 10" | "win10" | "10" | "10240" | "2016" | "2019" => Ok(TargetOs::Windows10),
            "windows 10 20h1" | "win10 20h1" | "20h1" | "19041" | "2020" => {
                Ok(TargetOs::Windows10_20H1)
            }
            _ => Err(format!(
                "Unknown target OS {text:?}. Expected one of: win2k, xp, vista, win7, win8, win10, 20h1"
            )),
        }
    }
}

impl fmt::Display for TargetOs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TargetOs::Win2k => write!(f, "2000"),
            TargetOs::WindowsXP => write!(f, "XP"),
            TargetOs::WindowsVista => write!(f, "Vista"),
            TargetOs::Windows7 => write!(f, "7"),
            TargetOs::Windows8 => write!(f, "8"),
            TargetOs::Windows10 => write!(f, "10"),
            TargetOs::Windows10_20H1 => write!(f, "10_20h1"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetArch {
    Win32,
    X64,
    ARM64,
}

impl TargetArch {
    pub fn from_rust_target(host: &str) -> Result<Self, String> {
        match host.to_ascii_lowercase().as_str() {
            "i686-pc-windows-msvc" => Ok(TargetArch::Win32),
            "x86_64-pc-windows-msvc" => Ok(TargetArch::X64),
            "aarch64-pc-windows-msvc" => Ok(TargetArch::ARM64),
            _ => Err(format!("Target {} is not supported!", host)),
        }
    }

    pub fn rust_target(self) -> &'static str {
        match self {
            TargetArch::Win32 => "i686-pc-windows-msvc",
            TargetArch::X64 => "x86_64-pc-windows-msvc",
            TargetArch::ARM64 => "aarch64-pc-windows-msvc",
        }
    }

    pub fn cargo_target_rustflags_env(self) -> String {
        let triple = self.rust_target().to_ascii_uppercase().replace('-', "_");
        format!("CARGO_TARGET_{triple}_RUSTFLAGS")
    }
}

impl FromStr for TargetArch {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.to_ascii_lowercase().as_str() {
            "win32" | "32" | "x86" | "86" | "i686" | "x32" => Ok(TargetArch::Win32),
            "64" | "x64" | "x86_64" | "x8664" | "amd64" => Ok(TargetArch::X64),
            "arm" | "aarch64" | "arm64" => Ok(TargetArch::ARM64),
            _ => Err(format!(
                "Unknown target architecture {text:?}. Expected one of: x86, x64, arm64"
            )),
        }
    }
}

impl fmt::Display for TargetArch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Win32 => write!(f, "Win32"),
            Self::X64 => write!(f, "x64"),
            Self::ARM64 => write!(f, "ARM64"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subsystem {
    Windows,
    Console,
}

impl FromStr for Subsystem {
    type Err = String;

    fn from_str(subsystem: &str) -> Result<Self, Self::Err> {
        match subsystem.to_lowercase().as_ref() {
            "window" | "windows" | "win" | "w" | "gui" | "g" | "ui" | "u" => Ok(Self::Windows),
            "console" | "command" | "line" | "c" => Ok(Self::Console),
            _ => Err(format!(
                "Unknown subsystem {subsystem:?}. Expected one of: console, windows"
            )),
        }
    }
}

impl fmt::Display for Subsystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Subsystem::Windows => write!(f, "WINDOWS"),
            Subsystem::Console => write!(f, "CONSOLE"),
        }
    }
}

/// Validates a component version string to prevent path traversal and invalid filenames.
pub fn validate_version(version: &str) -> Result<(), String> {
    if version.is_empty() {
        return Err("Version string must not be empty".to_string());
    }
    if version.starts_with('.') || version.contains("..") {
        return Err(format!("Invalid version string {version:?}"));
    }
    if !version
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
    {
        return Err(format!(
            "Invalid version string {version:?}: only ASCII alphanumeric and '._+-' are allowed"
        ));
    }
    Ok(())
}

/// Returns the user-level global cache directory for thunk components.
///
/// Precedence:
/// 1. `THUNK_CACHE_DIR` environment variable
/// 2. Platform cache directory (`%LOCALAPPDATA%\thunk`, `$XDG_CACHE_HOME/thunk`,
///    `~/Library/Caches/thunk`, or `~/.cache/thunk`)
pub fn cache_dir() -> Option<PathBuf> {
    if let Ok(custom) = env::var(ENV_VAR_CACHE_DIR) {
        if !custom.is_empty() {
            return Some(PathBuf::from(custom));
        }
    }

    #[cfg(target_os = "windows")]
    {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("thunk"))
    }

    #[cfg(target_os = "macos")]
    {
        env::var_os("HOME")
            .map(PathBuf::from)
            .map(|p| p.join("Library").join("Caches").join("thunk"))
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
            .map(|p| p.join("thunk"))
    }
}

fn unique_temp_path(parent: &Path, base_name: &str, suffix: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    parent.join(format!("{base_name}.{pid}.{seq}.{suffix}"))
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Resolves the version string for a component from its env var or default.
pub fn resolve_version(component: Component) -> String {
    env::var(component.env_version()).unwrap_or_else(|_| component.default_version().to_string())
}

/// Returns the expected path in the global cache directory for a given component and version.
/// Returns `None` if no cache directory can be determined or if `version` fails validation.
pub fn component_cache_path(component: Component, version: &str) -> Option<PathBuf> {
    validate_version(version).ok()?;
    cache_dir().map(|dir| dir.join(component.cache_subdir()).join(version))
}

/// Downloads and extracts a component into `target_dir` atomically using a unique sibling temp
/// directory. When `force` is true and `target_dir` already exists, moves the old directory aside
/// before swapping in the new one and rolls back on failure.
pub fn install_to_dir(
    component: Component,
    version: &str,
    url_override: Option<&str>,
    target_dir: &Path,
    force: bool,
) -> Result<PathBuf, String> {
    validate_version(version)?;

    if !force && target_dir.exists() {
        return Ok(target_dir.to_path_buf());
    }

    let parent = target_dir
        .parent()
        .ok_or_else(|| format!("Invalid target directory: {:?}", target_dir))?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to create cache directory {:?}: {e}", parent))?;

    let default_url = component.download_url(version);
    let url = url_override.unwrap_or(&default_url);

    let file_name = target_dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("Invalid target directory name: {:?}", target_dir))?;
    let tmp_dir = unique_temp_path(parent, file_name, "tmp");
    let _guard = TempDirGuard(tmp_dir.clone());

    download_and_extract(url, parent, &tmp_dir, component.compressed_type())?;

    let mut backup_dir = None;
    if force && target_dir.exists() {
        let backup = unique_temp_path(parent, file_name, "old.tmp");
        fs::rename(target_dir, &backup).map_err(|e| {
            format!(
                "Failed to move existing cache directory {:?} aside: {e}",
                target_dir
            )
        })?;
        backup_dir = Some(backup);
    }

    match fs::rename(&tmp_dir, target_dir) {
        Ok(()) => {
            if let Some(backup) = backup_dir {
                let _ = fs::remove_dir_all(&backup);
            }
            Ok(target_dir.to_path_buf())
        }
        Err(err) => {
            if let Some(backup) = backup_dir {
                let _ = fs::rename(&backup, target_dir);
                Err(format!(
                    "Failed to replace cache directory {:?}: {err}",
                    target_dir
                ))
            } else if target_dir.exists() {
                Ok(target_dir.to_path_buf())
            } else {
                Err(format!(
                    "Failed to move extracted archive from {:?} to {:?}: {err}",
                    tmp_dir, target_dir
                ))
            }
        }
    }
}

/// Resolves a component directory for building.
///
/// Precedence:
/// 1. Explicit env var (`VC_LTL` / `YY_THUNKS`)
/// 2. Global cache dir (`<cache_dir>/<component>/<version>`)
/// 3. Optional `fallback_dir` (e.g. Cargo `OUT_DIR`) if global cache dir is unavailable or not
///    writable.
///
/// If not already cached, downloads and extracts into the chosen cache directory.
pub fn resolve_component(
    component: Component,
    version: &str,
    fallback_dir: Option<&Path>,
) -> Result<PathBuf, String> {
    if let Ok(path) = env::var(component.env_path()) {
        if !path.is_empty() {
            return Ok(PathBuf::from(path));
        }
    }

    validate_version(version)?;

    let url_override = env::var(component.env_url()).ok().filter(|u| !u.is_empty());

    // 1. Reuse existing global cache if present (e.g. downloaded by thunk-cli)
    if let Some(global_path) = component_cache_path(component, version) {
        if global_path.exists() {
            return Ok(global_path);
        }
    }

    // 2. Reuse existing fallback directory if present
    if let Some(fallback) = fallback_dir {
        let fallback_path = fallback.join(component.unpack_name(version));
        if fallback_path.exists() {
            return Ok(fallback_path);
        }
    }

    // 3. Download into global cache if writable, otherwise fall back to fallback_dir
    if let Some(global_path) = component_cache_path(component, version) {
        let can_use_global = global_path
            .parent()
            .is_some_and(|parent| fs::create_dir_all(parent).is_ok());
        if can_use_global || fallback_dir.is_none() {
            return install_to_dir(
                component,
                version,
                url_override.as_deref(),
                &global_path,
                false,
            );
        }
    }

    let fallback = fallback_dir.ok_or_else(|| {
        format!(
            "Could not determine cache directory for {component}. Set {} or {}.",
            ENV_VAR_CACHE_DIR,
            component.env_path()
        )
    })?;
    let target = fallback.join(component.unpack_name(version));
    install_to_dir(component, version, url_override.as_deref(), &target, false)
}

/// Lists all cached versions of a component in the global cache directory.
pub fn list_cached_versions(component: Component) -> Result<Vec<(String, PathBuf)>, String> {
    let Some(base) = cache_dir().map(|d| d.join(component.cache_subdir())) else {
        return Ok(Vec::new());
    };
    if !base.exists() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::new();
    let read_dir = fs::read_dir(&base)
        .map_err(|e| format!("Failed to read cache directory {:?}: {e}", base))?;
    for entry in read_dir {
        let entry = entry.map_err(|e| format!("Failed to read cache entry: {e}"))?;
        let path = entry.path();
        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if !name.ends_with(".tmp") {
                    entries.push((name.to_string(), path));
                }
            }
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(entries)
}

/// Removes the global cache directory (or a single component's cache if specified).
pub fn clean_cache(component: Option<Component>) -> Result<Option<PathBuf>, String> {
    let Some(base) = cache_dir() else {
        return Ok(None);
    };
    let target = match component {
        Some(c) => base.join(c.cache_subdir()),
        None => base,
    };
    if target.exists() {
        fs::remove_dir_all(&target)
            .map_err(|e| format!("Failed to remove cache directory {:?}: {e}", target))?;
        Ok(Some(target))
    } else {
        Ok(None)
    }
}

/// Normalizes a GitHub release tag (e.g. `"v5.3.1"` -> `"5.3.1"`).
pub fn normalize_version(tag: &str) -> String {
    let trimmed = tag.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
        .to_string()
}

/// Fetches the latest release version for a component from GitHub Releases API.
#[cfg(feature = "native-download")]
pub fn fetch_latest_version(component: Component) -> Result<String, String> {
    let tag = native::fetch_latest_tag(component.latest_release_api_url())?;
    let version = normalize_version(&tag);
    validate_version(&version)?;
    Ok(version)
}

#[cfg(not(feature = "native-download"))]
pub fn fetch_latest_version(_component: Component) -> Result<String, String> {
    Err("Querying latest release requires the 'native-download' feature.".to_string())
}

#[cfg(any(feature = "native-download", test))]
pub(crate) fn parse_tag_name_from_json(body: &str) -> Option<String> {
    let key = "\"tag_name\"";
    let idx = body.find(key)?;
    let rest = body[idx + key.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_tag_name_from_json() {
        let sample = r#"{"url":"https://api.github.com/...", "tag_name": "v5.3.1", "name":"5.3.1"}"#;
        assert_eq!(parse_tag_name_from_json(sample).as_deref(), Some("v5.3.1"));
        assert_eq!(normalize_version("v5.3.1"), "5.3.1");
        assert_eq!(normalize_version("1.1.9"), "1.1.9");
    }

    #[test]
    fn test_validate_version() {
        assert!(validate_version("5.3.1").is_ok());
        assert!(validate_version("5.2.2-Beta2").is_ok());
        assert!(validate_version("1.1.9+build1").is_ok());

        assert!(validate_version("").is_err());
        assert!(validate_version("..").is_err());
        assert!(validate_version("../evil").is_err());
        assert!(validate_version("5.3/1").is_err());
        assert!(validate_version("5.3\\1").is_err());
        assert!(validate_version(".hidden").is_err());
        assert!(validate_version("5.3 1").is_err());
    }

    #[test]
    fn test_unique_temp_path() {
        let parent = Path::new("/tmp");
        let a = unique_temp_path(parent, "5.3.1", "tmp");
        let b = unique_temp_path(parent, "5.3.1", "tmp");
        assert_ne!(a, b);
        assert!(a.to_string_lossy().ends_with(".tmp"));
        assert!(b.to_string_lossy().ends_with(".tmp"));
    }

    #[test]
    fn test_from_str_rejects_unknown() {
        assert!("win11".parse::<TargetOs>().is_err());
        assert!("arm32".parse::<TargetArch>().is_err());
        assert!("invalid".parse::<Subsystem>().is_err());
        assert_eq!("xp".parse::<TargetOs>().unwrap(), TargetOs::WindowsXP);
        assert_eq!("win2k".parse::<TargetOs>().unwrap(), TargetOs::Win2k);
        assert_eq!("x86".parse::<TargetArch>().unwrap(), TargetArch::Win32);
        assert_eq!("windows".parse::<Subsystem>().unwrap(), Subsystem::Windows);
    }

    #[test]
    fn test_install_to_dir_rejects_invalid_version() {
        let err = install_to_dir(
            Component::VcLtl,
            "../evil",
            None,
            Path::new("/tmp/thunk-test-invalid"),
            false,
        );
        assert!(err.is_err());
    }

    #[test]
    fn test_cargo_target_rustflags_env() {
        assert_eq!(
            TargetArch::Win32.cargo_target_rustflags_env(),
            "CARGO_TARGET_I686_PC_WINDOWS_MSVC_RUSTFLAGS"
        );
        assert_eq!(
            TargetArch::X64.cargo_target_rustflags_env(),
            "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS"
        );
        assert_eq!(
            TargetArch::ARM64.cargo_target_rustflags_env(),
            "CARGO_TARGET_AARCH64_PC_WINDOWS_MSVC_RUSTFLAGS"
        );
    }

    #[test]
    fn test_os_and_arch_paths() {
        assert_eq!(
            TargetOs::Win2k.vc_ltl_lib_path(TargetArch::Win32),
            Some(PathBuf::from("TargetPlatform/5.1.2600.0/lib/Win32"))
        );
        assert_eq!(
            TargetOs::Win2k.yy_thunks_obj_path(TargetArch::Win32),
            Some(PathBuf::from("objs/x86/YY_Thunks_for_Win2K.obj"))
        );
        assert_eq!(TargetOs::Win2k.yy_thunks_obj_path(TargetArch::X64), None);
        assert_eq!(
            TargetOs::Win2k.subsystem_os_version(TargetArch::Win32),
            Some("5.00")
        );
        assert_eq!(
            TargetOs::Windows10_20H1.vc_ltl_lib_path(TargetArch::X64),
            Some(PathBuf::from("TargetPlatform/10.0.19041.0/lib/x64"))
        );
    }
}
