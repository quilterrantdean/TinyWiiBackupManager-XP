// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{Context, Result};
use std::{
    borrow::Cow,
    io::{Cursor, Read, Seek},
    net::{IpAddr, SocketAddr, TcpStream},
    time::Duration,
};
use twbm_http::timeout::CONNECT_TO_WII;
use wiiload::WIILOAD_PORT;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

pub fn connect(wii_ip: &str) -> Result<TcpStream> {
    let wii_ip = wii_ip.parse::<IpAddr>()?;
    let addr = SocketAddr::new(wii_ip, WIILOAD_PORT);
    let timeout = Duration::from_secs(CONNECT_TO_WII);

    let stream = TcpStream::connect_timeout(&addr, timeout)?;
    Ok(stream)
}

fn is_app_main_file(filename: &str) -> bool {
    matches!(filename.rsplit('/').next(), Some("boot.dol" | "boot.elf"))
}

fn find_app_main_file(
    archive: &mut ZipArchive<impl std::io::Read + std::io::Seek>,
) -> Option<String> {
    archive
        .file_names()
        .filter_map(Result::ok)
        .find(|filename| is_app_main_file(filename))
        .map(Cow::into_owned)
}

pub fn rebuild_zip<R: Read + Seek>(reader: R) -> Result<(Vec<u8>, Vec<String>)> {
    let mut archive = ZipArchive::new(reader)?;
    // WiiLoad rebuilds the ZIP in memory. Bound both declared and actual
    // uncompressed data to avoid exhausting a 32-bit process.
    const MAX_APP_BYTES: u64 = 128 * 1024 * 1024;
    if archive.decompressed_size().is_none_or(|size| size > u128::from(MAX_APP_BYTES)) {
        anyhow::bail!("WiiLoad ZIP exceeds the 128 MiB unpacked size limit");
    }
    let mut copied_total = 0u64;

    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(6));

    let app_main_file = find_app_main_file(&mut archive).context("Failed to find app main file")?;
    let (app_dir, _) = app_main_file
        .rsplit_once('/')
        .context("Failed to get app dir")?;

    let (_, app_name) = app_dir.rsplit_once('/').context("Failed to get app name")?;

    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let mut excluded_files = Vec::with_capacity(archive.len());

    for i in 0..archive.len() {
        let mut f = archive.by_index(i)?;
        let filename = f.name()?;

        // A prefix alone also matches sibling directories such as app-extra.
        // Never send traversal paths or symlinks to the Wii.
        if f.enclosed_name().is_none() || f.is_symlink()
            || filename.starts_with('/') || filename.contains(['\\', ':'])
            || filename.split('/').any(|part| part == ".." || part == ".")
        {
            anyhow::bail!("Unsafe entry in ZIP archive: {filename}");
        }
        if let Some(stripped_filename) = filename.strip_prefix(app_dir).filter(|suffix| suffix.starts_with('/')) {
            let new_filename = format!("{app_name}{stripped_filename}");

            if f.is_file() {
                writer.start_file(new_filename, options)?;
                let remaining = MAX_APP_BYTES - copied_total;
                let copied = std::io::copy(&mut (&mut f).take(remaining + 1), &mut writer)?;
                if copied > remaining {
                    anyhow::bail!("WiiLoad ZIP exceeds the 128 MiB unpacked size limit");
                }
                copied_total += copied;
            } else if f.is_dir() {
                writer.add_directory(new_filename, options)?;
            }
        } else {
            excluded_files.push(filename.into_owned());
        }
    }

    let data = writer.finish()?.into_inner();

    Ok((data, excluded_files))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excludes_sibling_prefix_and_rejects_traversal() {
        assert!(!is_app_main_file("apps/demo/notboot.dol"));
        assert!(is_app_main_file("apps/demo/boot.dol"));
        fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
            let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
            for (name, bytes) in entries {
                writer.start_file(*name, SimpleFileOptions::default()).unwrap();
                std::io::Write::write_all(&mut writer, bytes).unwrap();
            }
            writer.finish().unwrap().into_inner()
        }
        let input = archive(&[("apps/demo/boot.dol", b"boot"), ("apps/demo-extra/other", b"other")]);
        let (output, excluded) = rebuild_zip(Cursor::new(input)).unwrap();
        assert_eq!(excluded, ["apps/demo-extra/other"]);
        let zip = ZipArchive::new(Cursor::new(output)).unwrap();
        assert_eq!(zip.len(), 1);
        let input = archive(&[("apps/demo/boot.dol", b"boot"), ("apps/demo/../../evil", b"bad")]);
        assert!(rebuild_zip(Cursor::new(input)).is_err());
    }
}
