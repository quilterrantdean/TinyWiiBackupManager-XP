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
}
