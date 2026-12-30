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
) {
    let archive_name = format!(
        "{}.archive",
        unpack_dir
            .file_name()
            .and_then(|n| n.to_str())
            .expect("Invalid unpack directory name")
    );
    let archive_path = out_dir.join(&archive_name);
    let _guard = TempFileGuard(archive_path.clone());

    let curl_status = Command::new("curl")
        .args(["-Lkf", "-o", &archive_name, url])
        .current_dir(out_dir)
        .status()
        .expect("Curl is needed to download binaries!");

    if !curl_status.success() {
        panic!("Download libraries from {:?} failed", url);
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
        .expect("7z is needed to unpack libraries!");

    if !extract_status.success() {
        panic!("Unpack failed!");
    }
}
