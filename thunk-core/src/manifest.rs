use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    cache_dir, unique_temp_path, validate_version, Component, CompressedType, TargetArch, TargetOs,
};

pub const DEFAULT_MANIFEST_URL: &str =
    "https://raw.githubusercontent.com/felixmaker/thunk/master/thunk-core/manifest.json";
pub const ENV_VAR_MANIFEST_URL: &str = "THUNK_MANIFEST_URL";
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
const MANIFEST_FILENAME: &str = "manifest.json";

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Manifest {
    pub schema_version: u32,
    pub vc_ltl: ComponentManifest,
    pub yy_thunks: ComponentManifest,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ComponentManifest {
    pub latest: String,
    pub versions: BTreeMap<String, VersionEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VersionEntry {
    pub url: String,
    pub format: String,
    #[serde(default)]
    pub sha256: Option<String>,
    pub paths: BTreeMap<String, String>,
}

impl VersionEntry {
    pub fn compressed_type(&self) -> Result<CompressedType, String> {
        match self.format.to_ascii_lowercase().as_str() {
            "7z" | "sevenzip" | "7zip" => Ok(CompressedType::SevenZip),
            "zip" => Ok(CompressedType::Zip),
            other => Err(format!("Unsupported archive format in manifest: {other:?}")),
        }
    }
}

impl Manifest {
    /// Parses and validates a manifest JSON string.
    pub fn parse(json: &str) -> Result<Self, String> {
        let manifest: Manifest =
            serde_json::from_str(json).map_err(|e| format!("Failed to parse manifest.json: {e}"))?;
        if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported manifest schema_version {} (expected {MANIFEST_SCHEMA_VERSION})",
                manifest.schema_version
            ));
        }
        validate_version(&manifest.vc_ltl.latest)?;
        validate_version(&manifest.yy_thunks.latest)?;
        for (ver, entry) in &manifest.vc_ltl.versions {
            validate_version(ver)?;
            if let Some(sha) = &entry.sha256 {
                crate::normalize_sha256(sha)?;
            }
        }
        for (ver, entry) in &manifest.yy_thunks.versions {
            validate_version(ver)?;
            if let Some(sha) = &entry.sha256 {
                crate::normalize_sha256(sha)?;
            }
        }
        Ok(manifest)
    }

    /// Loads the built-in manifest embedded at compile time.
    pub fn builtin() -> Self {
        Self::parse(include_str!("../manifest.json"))
            .expect("Built-in thunk-core/manifest.json must be valid")
    }

    /// Loads the cached `<cache_dir>/manifest.json` if it exists and is valid, otherwise falls back
    /// to the built-in manifest.
    pub fn load_local_or_builtin() -> Self {
        if let Some(path) = cached_manifest_path() {
            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(manifest) = Self::parse(&content) {
                    return manifest;
                }
            }
        }
        Self::builtin()
    }

    pub fn component(&self, component: Component) -> &ComponentManifest {
        match component {
            Component::VcLtl => &self.vc_ltl,
            Component::YyThunks => &self.yy_thunks,
        }
    }

    pub fn latest_version(&self, component: Component) -> &str {
        &self.component(component).latest
    }

    pub fn version_entry(&self, component: Component, version: &str) -> Option<&VersionEntry> {
        self.component(component).versions.get(version)
    }

    /// Returns the relative library/obj path for `(component, version, os, arch)` if declared in
    /// the manifest.
    pub fn target_relative_path(
        &self,
        component: Component,
        version: &str,
        os: TargetOs,
        arch: TargetArch,
    ) -> Option<PathBuf> {
        let key = target_manifest_key(os, arch);
        self.version_entry(component, version)
            .and_then(|entry| entry.paths.get(&key))
            .map(PathBuf::from)
    }
}

/// Returns the manifest path lookup key for an OS/Arch pair (e.g. `"xp-x86"`, `"20h1-x64"`).
pub fn target_manifest_key(os: TargetOs, arch: TargetArch) -> String {
    let os_key = match os {
        TargetOs::Win2k => "win2k",
        TargetOs::WindowsXP => "xp",
        TargetOs::WindowsVista => "vista",
        TargetOs::Windows7 => "win7",
        TargetOs::Windows8 => "win8",
        TargetOs::Windows10 => "win10",
        TargetOs::Windows10_20H1 => "20h1",
    };
    let arch_key = match arch {
        TargetArch::Win32 => "x86",
        TargetArch::X64 => "x64",
        TargetArch::ARM64 => "arm64",
    };
    format!("{os_key}-{arch_key}")
}

/// Returns the manifest URL from `THUNK_MANIFEST_URL` or the default repository URL.
pub fn manifest_url() -> String {
    env::var(ENV_VAR_MANIFEST_URL)
        .ok()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| DEFAULT_MANIFEST_URL.to_string())
}

/// Returns the path where the fetched remote manifest is stored in the global cache directory.
pub fn cached_manifest_path() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(MANIFEST_FILENAME))
}

/// Saves a validated manifest JSON string atomically to `<cache_dir>/manifest.json`.
pub fn save_cached_manifest(json: &str) -> Result<PathBuf, String> {
    let _ = Manifest::parse(json)?;
    let path = cached_manifest_path().ok_or_else(|| {
        format!(
            "Could not determine cache directory. Set {}.",
            crate::ENV_VAR_CACHE_DIR
        )
    })?;
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid manifest path: {:?}", path))?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to create cache directory {:?}: {e}", parent))?;

    let tmp_path = unique_temp_path(parent, MANIFEST_FILENAME, "tmp");
    fs::write(&tmp_path, json)
        .map_err(|e| format!("Failed to write temp manifest {:?}: {e}", tmp_path))?;
    if let Err(err) = fs::rename(&tmp_path, &path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to save manifest to {:?}: {err}", path));
    }
    Ok(path)
}

/// Lists immediate entries inside `root` (up to a small cap) for diagnostic error messages.
pub(crate) fn summarize_dir_contents(root: &Path) -> String {
    let Ok(read_dir) = fs::read_dir(root) else {
        return "(unable to read directory)".to_string();
    };
    let mut names: Vec<String> = read_dir
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .take(20)
        .collect();
    names.sort();
    if names.is_empty() {
        "(empty)".to_string()
    } else {
        names.join(", ")
    }
}
