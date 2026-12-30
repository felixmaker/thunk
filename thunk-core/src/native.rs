use std::io::Cursor;
use std::path::Path;
use std::time::Duration;

use reqwest::blocking::Client;

use crate::CompressedType;

fn build_client() -> Result<Client, String> {
    Client::builder()
        .user_agent(concat!("thunk/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(10 * 60))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))
}

pub fn download_and_extract(
    url: &str,
    _out_dir: &Path,
    unpack_dir: &Path,
    compressed_type: CompressedType,
    expected_sha256: Option<&str>,
) -> Result<(), String> {
    let client = build_client()?;
    let bytes = client
        .get(url)
        .send()
        .map_err(|e| format!("Download libraries from {url:?} failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Download libraries from {url:?} failed with HTTP error: {e}"))?
        .bytes()
        .map_err(|e| format!("Failed to read downloaded bytes: {e}"))?;

    if let Some(expected) = expected_sha256 {
        crate::verify_sha256_bytes(&bytes, expected, url)?;
    }

    let reader = Cursor::new(bytes);
    match compressed_type {
        CompressedType::SevenZip => sevenz_rust2::decompress(reader, unpack_dir)
            .map_err(|e| format!("Failed to decompress 7z archive: {e}")),
        CompressedType::Zip => zip::ZipArchive::new(reader)
            .map_err(|e| format!("Failed to read zip archive: {e}"))?
            .extract(unpack_dir)
            .map_err(|e| format!("Failed to extract zip archive: {e}")),
    }
}

pub fn fetch_text(url: &str) -> Result<String, String> {
    let client = build_client()?;
    client
        .get(url)
        .send()
        .map_err(|e| format!("Failed to fetch {url}: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP error fetching {url}: {e}"))?
        .text()
        .map_err(|e| format!("Failed to read response from {url}: {e}"))
}

pub fn fetch_latest_tag(api_url: &str) -> Result<String, String> {
    let client = build_client()?;
    let body = client
        .get(api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("Failed to query latest release from {api_url}: {e}"))?
        .error_for_status()
        .map_err(|e| format!("GitHub API returned HTTP error for {api_url}: {e}"))?
        .text()
        .map_err(|e| format!("Failed to read GitHub API response: {e}"))?;

    crate::parse_tag_name_from_json(&body)
        .ok_or_else(|| format!("Could not find tag_name in response from {api_url}"))
}
