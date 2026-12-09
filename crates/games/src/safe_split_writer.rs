// SPDX-License-Identifier: GPL-3.0-only

use std::{
    fs::{File, OpenOptions},
    io::{self, Seek, Write},
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

/// Creates each output part exclusively, so existing files are never truncated.
pub struct SafeSplitWriter<F> {
    dir: PathBuf,
    name: F,
    limit: Option<NonZeroUsize>,
    offset: usize,
    files: Vec<File>,
}

fn create_part(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

impl<F: Fn(usize) -> String> SafeSplitWriter<F> {
    pub fn create(dir: impl Into<PathBuf>, name: F, limit: Option<NonZeroUsize>) -> io::Result<Self> {
        let dir = dir.into();
        let first = create_part(&dir.join(name(0)))?;
        Ok(Self { dir, name, limit, offset: 0, files: vec![first] })
    }

    pub fn finalize(mut self, header: Option<&[u8]>) -> io::Result<()> {
        if let Some(header) = header {
            self.files[0].rewind()?;
            self.files[0].write_all(header)?;
        }
        self.flush()?;
        for file in &self.files {
            file.sync_all()?;
        }
        Ok(())
    }
}

impl<F: Fn(usize) -> String> Write for SafeSplitWriter<F> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() { return Ok(0); }
        if self.limit.is_some_and(|limit| self.offset == limit.get()) {
            let path = self.dir.join((self.name)(self.files.len()));
            self.files.push(create_part(&path)?);
            self.offset = 0;
        }
        let length = self.limit.map_or(data.len(), |limit| data.len().min(limit.get() - self.offset));
        let count = self.files.last_mut().expect("first part exists").write(&data[..length])?;
        if self.limit.is_some() { self.offset += count; }
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        for file in &mut self.files { file.flush()?; }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_to_replace_first_or_later_part() {
        let dir = tempfile::tempdir().unwrap();
        let name = |i| format!("part{i}");
        std::fs::write(dir.path().join("part0"), b"original").unwrap();
        assert!(SafeSplitWriter::create(dir.path(), name, NonZeroUsize::new(2)).is_err());
        assert_eq!(std::fs::read(dir.path().join("part0")).unwrap(), b"original");
        std::fs::remove_file(dir.path().join("part0")).unwrap();
        std::fs::write(dir.path().join("part1"), b"keep").unwrap();
        let mut writer = SafeSplitWriter::create(dir.path(), name, NonZeroUsize::new(2)).unwrap();
        assert!(writer.write_all(b"abcd").is_err());
        assert_eq!(std::fs::read(dir.path().join("part1")).unwrap(), b"keep");
    }
    #[test]
    fn writes_parts_and_finalizes_header() {
        let dir = tempfile::tempdir().unwrap();
        let mut writer = SafeSplitWriter::create(dir.path(), |i| format!("part{i}"), NonZeroUsize::new(2)).unwrap();
        writer.write_all(b"abcd").unwrap();
        writer.finalize(Some(b"XY")).unwrap();
        assert_eq!(std::fs::read(dir.path().join("part0")).unwrap(), b"XY");
        assert_eq!(std::fs::read(dir.path().join("part1")).unwrap(), b"cd");
    }
}
