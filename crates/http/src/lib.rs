// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{Context, Result, bail};
use std::{fs, io::{self, Cursor, Read, Write}, path::Path};
use zip::{ZipArchive, read::{ExtractOptions, SymlinkExtractAction}};

const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

// in seconds
pub mod timeout {
    pub const GENERIC_DOWNLOAD: u64 = 300;
    pub const GENERIC_API: u64 = 30;
    pub const CONNECT_TO_WII: u64 = 10;
    pub const SEND_TO_WII: u64 = 600;
}

// Keep downloads bounded on 32-bit systems, even if the server omits or lies
// about Content-Length. Some consumers still hold multiple copies in memory.
const MAX_RESPONSE_BYTES: u64 = 128 * 1024 * 1024;

pub struct HttpResponse {
    pub status_code: u16,
    body: Vec<u8>,
}

impl HttpResponse {
    pub fn as_str(&self) -> Result<&str, std::str::Utf8Error> {
        std::str::from_utf8(&self.body)
    }
    pub fn into_bytes(self) -> Vec<u8> { self.body }
}

fn read_bounded(reader: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        bail!("HTTP response exceeds the {limit}-byte limit");
    }
    Ok(bytes)
}

/// Issue a GET while retaining its status, with a bounded response body.
pub fn get_response(uri: &str, timeout: u64) -> Result<HttpResponse> {
    let response = minreq::get(uri)
        .with_header("User-Agent", USER_AGENT)
        .with_timeout(timeout)
        .with_max_redirects(10)
        .send_lazy()?;
    let status_code = response.status_code;
    let body = read_bounded(response, MAX_RESPONSE_BYTES)?;
    Ok(HttpResponse { status_code, body })
}

pub fn get_bytes(uri: &str, timeout: u64) -> Result<Vec<u8>> {
    let resp = get_response(uri, timeout)?;
    if resp.status_code >= 400 {
        bail!("error downloading {}: {}", uri, resp.status_code);
    }
    Ok(resp.into_bytes())
}

pub fn post_bytes(uri: &str, data: &[u8], timeout: u64) -> Result<Vec<u8>> {
    let response = minreq::post(uri)
        .with_header("User-Agent", USER_AGENT)
        .with_timeout(timeout)
        .with_max_redirects(10)
        .with_body(data)
        .send_lazy()?;
    if response.status_code >= 400 {
        bail!("error downloading {}: {}", uri, response.status_code);
    }
    read_bounded(response, MAX_RESPONSE_BYTES)
}

pub fn get_string(uri: &str, timeout: u64) -> Result<String> {
    let bytes = get_bytes(uri, timeout)?;
    let s = String::from_utf8(bytes)?;

    Ok(s)
}

// Do not truncate a file created by another operation between the existence
// check and the download. Remove an incomplete file if writing fails.
fn write_new_file(dest: &Path, bytes: &[u8]) -> Result<bool> {
    let mut file = match fs::OpenOptions::new().write(true).create_new(true).open(dest) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    if let Err(error) = file.write_all(bytes).and_then(|_| file.flush()) {
        drop(file);
        let _ = fs::remove_file(dest);
        return Err(error.into());
    }
    Ok(true)
}

/// Downloads a file, creating the parent directory if needed
/// Skips if the file already exists
pub fn download_file(uri: &str, dest: &Path) -> Result<bool> {
    if fs::symlink_metadata(dest).is_ok() {
        // already exists, skipping
        return Ok(false);
    }

    let dest_parent = dest.parent().context("invalid path")?;
    fs::create_dir_all(dest_parent)?;

    let bytes = get_bytes(uri, timeout::GENERIC_DOWNLOAD)?;
    write_new_file(dest, &bytes)
}

pub fn download_file_with_fallback(uri: &str, dest: &Path, fallback: &str) -> Result<bool> {
    match download_file(uri, dest) {
        Ok(downloaded) => Ok(downloaded),
        Err(_) => download_file(fallback, dest),
    }
}

pub fn download_and_extract_zip(uri: &str, dest: &Path) -> Result<()> {
    let bytes = get_bytes(uri, timeout::GENERIC_DOWNLOAD)?;
    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor)?;
    fs::create_dir_all(dest)?;
    archive.extract_with_options(dest, ExtractOptions::default()
        .with_size_limit(2 * 1024 * 1024 * 1024)
        .symlink_action(SymlinkExtractAction::NoExtract)
        .enforce_header_consistency(true))?;

    Ok(())
}

pub fn post_then_download_file(uri: &str, data: &[u8], dest: &Path) -> Result<bool> {
    if fs::symlink_metadata(dest).is_ok() {
        // already exists, skipping
        return Ok(false);
    }

    let dest_parent = dest.parent().context("invalid path")?;
    fs::create_dir_all(dest_parent)?;

    let bytes = post_bytes(uri, data, timeout::GENERIC_DOWNLOAD)?;
    write_new_file(dest, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_stream_without_relying_on_headers() {
        assert_eq!(read_bounded(&b"abc"[..], 3).unwrap(), b"abc");
        assert!(read_bounded(&b"abcd"[..], 3).is_err());
    }
}
