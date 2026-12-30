use std::io::Cursor;
use std::path::Path;
use std::time::Duration;

use reqwest::blocking::Client;

use crate::CompressedType;

pub fn download_and_extract(
    url: &str,
    _out_dir: &Path,
    unpack_dir: &Path,
    compressed_type: CompressedType,
) {
    let client = Client::builder()
        .timeout(Duration::from_secs(10 * 60))
        .build()
        .expect("Failed to build HTTP client");
    let reader = Cursor::new(
        client
            .get(url)
            .send()
            .expect("Download libraries failed")
            .error_for_status()
            .expect("Download libraries failed with HTTP error")
            .bytes()
            .expect("Failed to read downloaded bytes"),
    );
    match compressed_type {
        CompressedType::SevenZip => {
            sevenz_rust2::decompress(reader, unpack_dir).expect("Failed to decompress 7z archive");
        }
        CompressedType::Zip => {
            zip::ZipArchive::new(reader)
                .expect("Failed to read zip archive")
                .extract(unpack_dir)
                .expect("Failed to extract zip archive");
        }
    }
}
