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

// Refuse all detected multipart layouts, including gaps and parts beyond 3.
// Moving any subset can corrupt a game. Explicit part-zero names are also
// refused because a missing last part cannot be inferred from the directory.
fn reject_split_game(path: &Path) -> Result<()> {
    let Some(name) = path.file_name().and_then(OsStr::to_str) else { return Ok(()); };
    let name = name.to_ascii_lowercase();
    if name.ends_with(".part0.iso") {
        bail!("Cannot normalize a split game safely: {}", path.display());
    }
    let pattern = name.strip_suffix(".wbfs").map(|base| format!("{base}.wbf"))
        .or_else(|| name.strip_suffix(".iso").map(|_| format!("{name}.")));
    let Some(prefix) = pattern else { return Ok(()); };
    let parent = path.parent().unwrap_or(Path::new("."));
    for entry in fs::read_dir(parent)? {
        let name = entry?.file_name().to_string_lossy().to_ascii_lowercase();
        if name.strip_prefix(prefix.as_str()).and_then(|n| n.parse::<u64>().ok()).is_some_and(|n| n > 0) {
            bail!("Cannot normalize a split game safely: {}", path.display());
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
    #[test]
    fn rejects_later_or_missing_split_parts() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("test.wbfs");
        fs::write(&first, b"a").unwrap();
        assert!(reject_split_game(&first).is_ok());
        fs::write(dir.path().join("test.wbf4"), b"b").unwrap();
        assert!(reject_split_game(&first).is_err());
        assert!(reject_split_game(&dir.path().join("test.part0.iso")).is_err());
    }

}
