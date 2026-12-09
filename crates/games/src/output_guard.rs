// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{Context, Result, bail};
use std::{fs::File, io, path::Path};

/// Reject outputs that already identify any input part, including hard links.
/// Never truncate a destination if its identity cannot be checked.
pub fn ensure_distinct(inputs: &[File], output: &Path) -> Result<()> {
    let target = match File::open(output) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).context("Cannot inspect output file safely"),
    };
    let target = same_file::Handle::from_file(target).context("Cannot identify output file")?;
    for input in inputs {
        let input = same_file::Handle::from_file(input.try_clone()?)
            .context("Cannot identify input file")?;
        if input == target {
            bail!("Output file is the same as an input file; choose a different destination");
        }
    }
    Ok(())
}

/// SplitWriter can create or truncate multiple part names. Reject importing
/// from any existing file in its target directory, including hard links, before
/// creating the first part. This conservative check also protects later parts.
pub fn ensure_distinct_from_directory(inputs: &[File], directory: &Path) -> Result<()> {
    for entry in std::fs::read_dir(directory).context("Cannot inspect import directory")? {
        let entry = entry?;
        // Follow symlinks as well: a destination symlink can identify an input.
        if !entry.file_type()?.is_dir() {
            ensure_distinct(inputs, &entry.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_same_file_and_hard_link() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("source");
        let alias = dir.path().join("alias");
        std::fs::write(&input, b"data").unwrap();
        let file = File::open(&input).unwrap();
        assert!(ensure_distinct(&[file.try_clone().unwrap()], &input).is_err());
        std::fs::hard_link(&input, &alias).unwrap();
        assert!(ensure_distinct(&[file.try_clone().unwrap()], &alias).is_err());
        assert!(ensure_distinct(&[file], &dir.path().join("new")).is_ok());
        assert_eq!(std::fs::read(input).unwrap(), b"data");
    }
    #[test]
    fn protects_every_existing_part_in_import_directory() {
        let dir = tempfile::tempdir().unwrap();
        let game_dir = dir.path().join("game");
        std::fs::create_dir(&game_dir).unwrap();
        let source = dir.path().join("source");
        std::fs::write(&source, b"source").unwrap();
        let file = File::open(&source).unwrap();
        let alias = game_dir.join("game.wbf1");
        std::fs::hard_link(&source, &alias).unwrap();
        assert!(ensure_distinct_from_directory(&[file.try_clone().unwrap()], &game_dir).is_err());
        assert_eq!(std::fs::read(&source).unwrap(), b"source");
        std::fs::remove_file(alias).unwrap();
        std::fs::write(game_dir.join("unrelated"), b"other").unwrap();
        assert!(ensure_distinct_from_directory(&[file], &game_dir).is_ok());
    }

}
