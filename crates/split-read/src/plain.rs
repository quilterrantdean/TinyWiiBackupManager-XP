// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use crate::part::Part;
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Seek},
};

#[derive(Debug)]
pub struct SplitFileReader {
    parts: VecDeque<Part>,
    total_size: u64,
}

impl SplitFileReader {
    pub fn new(files: impl IntoIterator<Item = File>) -> io::Result<Self> {
        let files = files.into_iter();
        let mut parts = VecDeque::with_capacity(files.size_hint().0);
        let mut total_size = 0;

        for mut file in files {
            file.rewind()?;
            let part = Part::try_new(file)?;
            total_size += part.size;
            parts.push_back(part);
        }

        Ok(Self { parts, total_size })
    }

    #[inline]
    pub fn total_size(&self) -> u64 {
        self.total_size
    }
}

impl Read for SplitFileReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }

        while let Some(part) = self.parts.front_mut() {
            if part.size == 0 {
                self.parts.pop_front();
                continue;
            }
            let limit = part.size.min(buf.len() as u64) as usize;
            let n = part.file.read(&mut buf[..limit])?;
            if n == 0 {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Source part was truncated during reading"));
            }
            part.size -= n as u64;
            return Ok(n);
        }

        Ok(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_truncated_part() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("part");
        std::fs::write(&path, b"abcdef").unwrap();
        let file = File::open(&path).unwrap();
        let mut reader = SplitFileReader::new([file]).unwrap();
        std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(2).unwrap();
        assert_eq!(reader.read_to_end(&mut Vec::new()).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
    }
    #[test]
    fn joins_part_contents() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        std::fs::write(&a, b"abc").unwrap();
        std::fs::write(&b, b"def").unwrap();
        let mut reader = SplitFileReader::new([File::open(a).unwrap(), File::open(b).unwrap()]).unwrap();
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"abcdef");
    }
}
