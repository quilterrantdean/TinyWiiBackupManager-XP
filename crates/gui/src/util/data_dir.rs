// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use directories::ProjectDirs;
use std::{fs, path::{Path, PathBuf}};

pub fn get_data_dir() -> Option<PathBuf> {
    match is_portable() {
        true => get_portable_dir(),
        false => get_user_dir().or_else(get_portable_dir),
    }
}

pub(crate) fn is_portable() -> bool {
    std::env::current_exe().is_ok_and(|path| is_portable_path(&path))
}

fn is_portable_path(current_exe: &Path) -> bool {
    let Some(stem) = current_exe
        .file_stem()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
    else {
        return false;
    };

    if ["not-portable", "notportable", "no-portable", "noportable"]
        .into_iter()
        .any(|s| stem.contains(s))
    {
        return false;
    }

    if stem.contains("portable") {
        return true;
    }

    // if parent is a drive root
    current_exe.parent().and_then(|p| p.parent()).is_none()
}

fn get_user_dir() -> Option<PathBuf> {
    ProjectDirs::from("it", "mq1", "TinyWiiBackupManager")
        .map(|proj| proj.data_dir().to_path_buf())
        .and_then(|data_dir| match data_dir.exists() {
            false => fs::create_dir_all(&data_dir).is_ok().then_some(data_dir),
            true => Some(data_dir),
        })
}

fn get_portable_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|path| path.with_file_name("TinyWiiBackupManager-data"))
        .and_then(|data_dir| match data_dir.exists() {
            false => fs::create_dir_all(&data_dir).is_ok().then_some(data_dir),
            true => Some(data_dir),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_filename_and_explicit_opt_out() {
        assert!(is_portable_path(Path::new("app/TinyWiiBackupManager-v1-windows-xp-x86-portable.exe")));
        assert!(!is_portable_path(Path::new("app/TinyWiiBackupManager-not-portable.exe")));
        assert!(!is_portable_path(Path::new("app/TinyWiiBackupManager.exe")));
    }
}
