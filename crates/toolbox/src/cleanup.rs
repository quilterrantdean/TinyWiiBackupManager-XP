// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use crate::{ToolboxGroup, ToolboxItem};
use anyhow::{Context, Result, bail};
use std::{
    ffi::OsStr,
    fs::{self, DirEntry, File},
    path::{Path, PathBuf},
};
use twbm_common::util::make_game_dir_name;

fn scan_dir_for_discs(path: &Path) -> Result<Vec<(PathBuf, wii_disc_info::Meta)>> {
    fn try_open_entry(
        entry: Result<DirEntry, std::io::Error>,
    ) -> Option<(PathBuf, wii_disc_info::Meta)> {
        let path = entry.ok()?.path();
        let mut f = File::open(&path).ok()?;
        let meta = wii_disc_info::Meta::read(&mut f).ok()?;
        if !matches!(meta.format(), wii_disc_info::Format::Iso | wii_disc_info::Format::Wbfs | wii_disc_info::Format::Ciso) {
            return None;
        }
        Some((path, meta))
    }

    let discs = fs::read_dir(path)?.filter_map(try_open_entry).collect();

    Ok(discs)
}

fn make_disc_filename(path: &Path, meta: &wii_disc_info::Meta) -> String {
    let ext = match meta.format() {
        wii_disc_info::Format::Iso => "iso",
        wii_disc_info::Format::Wbfs => "wbfs",
        wii_disc_info::Format::Ciso => "ciso",
        _ => unreachable!(),
    };

    if path.file_name().and_then(OsStr::to_str).is_some_and(|name| name.ends_with(".part0.iso") || name.ends_with(".PART0.ISO")) {
        format!("{}.part0.iso", meta.game_id())
    } else if meta.is_wii() {
        format!("{}.{ext}", meta.game_id())
    } else {
        match meta.disc_number() {
            0 => format!("game.{ext}"),
            n => format!("disc{}.{ext}", n + 1),
        }
    }
}

// fs::rename may replace an existing file. Never destroy a different game.
fn rename_checked(source: impl AsRef<Path>, destination: impl AsRef<Path>) -> Result<()> {
    let source = source.as_ref();
    let destination = destination.as_ref();
    match fs::symlink_metadata(destination) {
        Ok(_) => {
            if same_file::is_same_file(source, destination).unwrap_or(false) {
                return Ok(());
            }
            bail!("Cannot rename {}: destination already exists: {}", source.display(), destination.display());
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("Cannot inspect rename destination"),
    }
    fs::rename(source, destination).with_context(|| format!("Cannot rename {} to {}", source.display(), destination.display()))
}

fn rename_split_files(
    disc_path: &Path,
    meta: &wii_disc_info::Meta,
    new_disc_path: &Path,
    games_dir: &Path,
) -> Result<()> {
    if meta.format() == wii_disc_info::Format::Wbfs {
        let wbf1_path = disc_path.with_extension("wbf1");
        if wbf1_path.exists() {
            let new_wbf1_path = new_disc_path.with_extension("wbf1");
            rename_checked(wbf1_path, new_wbf1_path)?;
        }
        let wbf2_path = disc_path.with_extension("wbf2");
        if wbf2_path.exists() {
            let new_wbf2_path = new_disc_path.with_extension("wbf2");
            rename_checked(wbf2_path, new_wbf2_path)?;
        }
        let wbf3_path = disc_path.with_extension("wbf3");
        if wbf3_path.exists() {
            let new_wbf3_path = new_disc_path.with_extension("wbf3");
            rename_checked(wbf3_path, new_wbf3_path)?;
        }
    } else if let Some(filename) = disc_path.file_name().and_then(OsStr::to_str).and_then(|s| {
        s.strip_suffix(".part0.iso")
            .or_else(|| s.strip_suffix(".PART0.ISO"))
    }) {
        let part1_orig = games_dir.join(format!("{filename}.part1.iso"));
        let part1_orig_uppercase = games_dir.join(format!("{filename}.PART1.ISO"));
        let part1_new = new_disc_path
            .with_extension("")
            .with_extension("part1")
            .with_added_extension("iso");

        if part1_orig.exists() {
            rename_checked(part1_orig, part1_new)?;
        } else if part1_orig_uppercase.exists() {
            rename_checked(part1_orig_uppercase, part1_new)?;
        }
    }

    Ok(())
}

// Until split renames can be committed as a transaction, leave every part
// untouched rather than moving only some parts on error or unusual layouts.
fn reject_split_game(path: &Path) -> Result<()> {
    let Some(name) = path.file_name().and_then(OsStr::to_str) else { return Ok(()); };
    let patterns = [
        (".part0.iso", ".part1.iso"), (".PART0.ISO", ".PART1.ISO"),
        (".wbfs", ".wbf1"), (".WBFS", ".WBF1"),
        (".iso", ".iso.1"), (".ISO", ".ISO.1"),
    ];
    for (suffix, next) in patterns {
        if let Some(base) = name.strip_suffix(suffix) {
            if path.with_file_name(format!("{base}{next}")).exists() {
                bail!("Cannot normalize split game safely; move all parts manually: {}", path.display());
            }
        }
    }
    Ok(())
}

fn adopt_orphaned_discs(games_dir: &Path) -> Result<()> {
    let entries = scan_dir_for_discs(games_dir)?;

    for (path, meta) in entries {
        reject_split_game(&path)?;
        let new_parent_name = make_game_dir_name(meta.game_id().as_str(), meta.game_title());
        let new_disc_filename = make_disc_filename(&path, &meta);

        let new_disc_parent = games_dir.join(new_parent_name);
        let new_path = new_disc_parent.join(&new_disc_filename);

        fs::create_dir_all(&new_disc_parent)?;
        rename_checked(&path, &new_path)?;

        // handle split files
        rename_split_files(&path, &meta, &new_path, games_dir)?;
    }

    Ok(())
}

fn readopt_parented_discs(games_dir: &Path) -> Result<()> {
    let all_dirs = fs::read_dir(games_dir)?
        .filter_map(Result::ok)
        .filter_map(|e| e.file_type().is_ok_and(|ft| ft.is_dir()).then_some(e));

    for dir in all_dirs {
        let path = dir.path();
        let discs = scan_dir_for_discs(&path)?;
        for (disc_path, _) in &discs {
            reject_split_game(disc_path)?;
        }

        match &discs[..] {
            [(disc_path, meta)] => {
                // rename disc
                let new_disc_filename = make_disc_filename(disc_path, meta);
                let new_disc_path = path.join(&new_disc_filename);
                rename_checked(disc_path, &new_disc_path)?;

                // rename eventual split files
                rename_split_files(disc_path, meta, &new_disc_path, &path)?;
            }
            [(disc0_path, _), (disc1_path, _)] => {
                let stem0 = disc0_path.file_stem().unwrap_or_default().to_string_lossy();
                let stem1 = disc1_path.file_stem().unwrap_or_default().to_string_lossy();

                if !((stem0 == "game" && stem1.starts_with("disc"))
                    || (stem1 == "game" && stem0.starts_with("disc")))
                {
                    // Ignore this directory, not the remaining games.
                    continue;
                }

                // rename discs
                for (disc_path, meta) in &discs {
                    let new_disc_filename = make_disc_filename(disc_path, meta);
                    let new_disc_path = path.join(&new_disc_filename);
                    rename_checked(disc_path, &new_disc_path)?;
                }
            }
            _ => {
                // Ignore this directory, not the remaining games.
                continue;
            }
        }

        let (_, meta) = &discs[0];
        let new_dir_name = make_game_dir_name(meta.game_id().as_str(), meta.game_title());
        let new_path = path.with_file_name(new_dir_name);

        if !new_path.exists() {
            rename_checked(path, &new_path)?;
        }
    }

    Ok(())
}

pub const ALL: &[ToolboxGroup] = {
    &[ToolboxGroup {
        label: "Cleanup",
        icon: "brush-cleaning",
        items: &[ToolboxItem {
            label: "Normalize paths (makes the game directories' layouts consistent)",
            run: |ctx| {
                let mount_point = ctx.config.mount_point.context("Invalid mount point")?;

                for dir in [mount_point.join("wbfs"), mount_point.join("games")] {
                    if fs::metadata(&dir).is_ok_and(|meta| meta.is_dir()) {
                        adopt_orphaned_discs(&dir)?;
                        readopt_parented_discs(&dir)?;
                    }
                }

                Ok("Paths successfully normalized".into())
            },
        }],
    }]
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rename_does_not_replace_a_different_file() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source");
        let dest = dir.path().join("dest");
        fs::write(&source, b"source").unwrap();
        fs::write(&dest, b"destination").unwrap();
        assert!(rename_checked(&source, &dest).is_err());
        assert_eq!(fs::read(source).unwrap(), b"source");
        assert_eq!(fs::read(dest).unwrap(), b"destination");
    }
    #[test]
    fn rename_same_file_is_noop() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("game.iso");
        fs::write(&file, b"data").unwrap();
        rename_checked(&file, &file).unwrap();
        assert_eq!(fs::read(file).unwrap(), b"data");
    }
}
