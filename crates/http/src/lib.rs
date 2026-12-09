// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{Context, Result, bail};
use std::{fs, io::Cursor, path::Path};
use zip::{ZipArchive, read::{ExtractOptions, SymlinkExtractAction}};

const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

// in seconds
pub mod timeout {
    pub const GENERIC_DOWNLOAD: u64 = 300;
    pub const GENERIC_API: u64 = 30;
    pub const CONNECT_TO_WII: u64 = 10;
    pub const SEND_TO_WII: u64 = 600;
}

/// Issue a GET while retaining the HTTP status for callers that distinguish
/// e.g. an absent optional resource from a network or authentication failure.
pub fn get_response(uri: &str, timeout: u64) -> Result<minreq::Response> {
    Ok(minreq::get(uri)
        .with_header("User-Agent", USER_AGENT)
        .with_timeout(timeout)
        .send()?)
}

pub fn get_bytes(uri: &str, timeout: u64) -> Result<Vec<u8>> {
    let resp = get_response(uri, timeout)?;

    if resp.status_code >= 400 {
        bail!("error downloading {}: {}", uri, resp.status_code);
    }

    let bytes = resp.into_bytes();
    Ok(bytes)
}

pub fn post_bytes(uri: &str, data: &[u8], timeout: u64) -> Result<Vec<u8>> {
    let resp = minreq::post(uri)
        .with_header("User-Agent", USER_AGENT)
        .with_timeout(timeout)
        .with_body(data)
        .send()?;

    if resp.status_code >= 400 {
        bail!("error downloading {}: {}", uri, resp.status_code);
    }

    let bytes = resp.into_bytes();
    Ok(bytes)
}

pub fn get_string(uri: &str, timeout: u64) -> Result<String> {
    let bytes = get_bytes(uri, timeout)?;
    let s = String::from_utf8(bytes)?;

    Ok(s)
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
    fs::write(dest, bytes)?;

    Ok(true)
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
    fs::write(dest, bytes)?;

    Ok(true)
}
