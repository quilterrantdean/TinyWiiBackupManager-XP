// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::Result;
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};
use zip::{ZipArchive, read::{ExtractOptions, SymlinkExtractAction}};

pub mod app;
pub mod manager;
pub mod meta;

pub fn import(root_path: &Path, paths: &[PathBuf], remove_sources: bool) -> Result<usize> {
    for path in paths {
        let mut file = File::open(path)?;
        let mut zip = ZipArchive::new(&mut file)?;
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
