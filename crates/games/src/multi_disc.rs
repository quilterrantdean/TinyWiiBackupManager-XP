// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{Context, Result, bail};
use std::{ffi::OsStr, fs::{self, File}, io, path::Path};

const SUFFIXES: [(&str, &str, &str); 6] = [
    (".part0.iso", ".part", ".iso"),
    (".PART0.ISO", ".PART", ".ISO"),
    (".wbfs", ".wbf", ""),
    (".WBFS", ".WBF", ""),
    (".iso", ".iso.", ""),
    (".ISO", ".ISO.", ""),
];

pub fn open_multi_disc_files(path: &Path) -> Result<Vec<File>> {
    let mut files = Vec::with_capacity(2);

    let filename = path
        .file_name()
        .and_then(OsStr::to_str)
        .context("invalid filename")?;

    files.push(File::open(path)?);

    for (suffix, mid, end) in SUFFIXES {
        if let Some(prefix) = filename.strip_suffix(suffix) {
            for i in 1u64.. {
                let discx_path = path.with_file_name(format!("{prefix}{mid}{i}{end}"));
                match File::open(&discx_path) {
                    Ok(file) => files.push(file),
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        // A gap is not an end-of-disc if a later part exists.
                        // Do not silently produce a truncated backup or hash.
                        let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
                        let expected_prefix = format!("{prefix}{mid}");
                        for entry in fs::read_dir(parent)? {
                            let name = entry?.file_name();
                            let Some(name) = name.to_str() else { continue; };
                            let candidate = if cfg!(windows) { name.to_ascii_lowercase() } else { name.to_owned() };
                            let prefix = if cfg!(windows) { expected_prefix.to_ascii_lowercase() } else { expected_prefix.clone() };
                            let end = if cfg!(windows) { end.to_ascii_lowercase() } else { end.to_owned() };
                            let number = candidate.strip_prefix(prefix.as_str()).and_then(|s| s.strip_suffix(end.as_str()));
                            if number.and_then(|s| s.parse::<u64>().ok()).is_some_and(|n| n > i) {
                                bail!("Missing split part {} while later part {} exists", discx_path.display(), name);
                            }
                        }
                        break;
                    }
                    Err(error) => return Err(error).with_context(|| format!("Cannot open split part {}", discx_path.display())),
                }
            }
            break;
        }
    }

    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_a_missing_part_if_a_later_part_exists() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("GAME.wbfs");
        fs::write(&first, b"first").unwrap();
        fs::write(dir.path().join("GAME.wbf2"), b"third").unwrap();
        assert!(open_multi_disc_files(&first).is_err());
        fs::write(dir.path().join("GAME.wbf1"), b"second").unwrap();
        assert_eq!(open_multi_disc_files(&first).unwrap().len(), 3);
    }
}
