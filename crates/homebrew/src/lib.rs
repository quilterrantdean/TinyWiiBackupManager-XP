// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{Context, Result, bail};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};
use zip::{ZipArchive, read::{ExtractOptions, SymlinkExtractAction}};

pub mod app;
pub mod manager;
pub mod meta;

pub fn import(root_path: &Path, paths: &[PathBuf], remove_sources: bool) -> Result<usize> {
    // Keep handles to every input, including archives processed later, so an
    // entry cannot overwrite an input archive or one of its hard links.
    let sources = paths.iter().map(same_file::Handle::from_path).collect::<std::io::Result<Vec<_>>>()?;
    for path in paths {
        let mut file = File::open(path)?;
        let mut zip = ZipArchive::new(&mut file)?;
        for index in 0..zip.len() {
            let entry = zip.by_index(index)?;
            let relative = entry.enclosed_name().context("Unsafe ZIP entry path")?;
            if entry.is_file() {
                let destination = root_path.join(relative);
                match fs::symlink_metadata(&destination) {
                    Ok(_) => {
                        let handle = same_file::Handle::from_path(&destination)
                            .context("Cannot inspect ZIP destination")?;
                        if sources.contains(&handle) {
                            bail!("ZIP extraction would overwrite an input archive: {}", destination.display());
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error).context("Cannot inspect ZIP destination"),
                }
            }
        }
        zip.extract_with_options(root_path, ExtractOptions::default()
            .with_size_limit(2 * 1024 * 1024 * 1024)
            .symlink_action(SymlinkExtractAction::NoExtract)
            .enforce_header_consistency(true))?;

        if remove_sources {
            fs::remove_file(path)?;
        }
    }

    Ok(paths.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    #[test]
    fn archive_cannot_overwrite_itself() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source.zip");
        let mut writer = ZipWriter::new(File::create(&path).unwrap());
        writer.start_file("source.zip", SimpleFileOptions::default()).unwrap();
        writer.write_all(b"not an archive").unwrap();
        writer.finish().unwrap();
        let before = fs::read(&path).unwrap();
        assert!(import(dir.path(), &[path.clone()], true).is_err());
        assert_eq!(fs::read(path).unwrap(), before);
    }
}
