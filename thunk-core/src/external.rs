use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::CompressedType;

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn download_and_extract(
    url: &str,
    out_dir: &Path,
    unpack_dir: &Path,
    _compressed_type: CompressedType, // 7z auto-detects format
    expected_sha256: Option<&str>,
) -> Result<(), String> {
    let archive_name = format!(
        "{}.archive",
        unpack_dir
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| "Invalid unpack directory name".to_string())?
    );
    let archive_path = out_dir.join(&archive_name);
    let _guard = TempFileGuard(archive_path.clone());

    let curl_status = Command::new("curl")
        .args(["-Lf", "-o", &archive_name, url])
        .current_dir(out_dir)
        .status()
        .map_err(|e| format!("curl is needed to download binaries: {e}"))?;

    if !curl_status.success() {
        return Err(format!("Download libraries from {url:?} failed"));
    }

    if let Some(expected) = expected_sha256 {
        crate::verify_sha256_file(&archive_path, expected, url)?;
    }

    let extract_status = Command::new("7z")
        .args([
            "x",
            "-aoa",
            &archive_name,
            &format!("-o{}", unpack_dir.to_string_lossy()),
        ])
        .current_dir(out_dir)
        .status()
        .map_err(|e| format!("7z is needed to unpack binaries: {e}"))?;

    if !extract_status.success() {
        return Err("Unpack failed".to_string());
    }

    Ok(())
}

pub fn fetch_text(url: &str) -> Result<String, String> {
    let output = Command::new("curl")
        .args(["-fsSL", url])
        .output()
        .map_err(|e| format!("curl is needed to fetch {url}: {e}"))?;
    if !output.status.success() {
        return Err(format!("Failed to fetch {url}"));
    }
    String::from_utf8(output.stdout).map_err(|e| format!("Response from {url} is not UTF-8: {e}"))
}
