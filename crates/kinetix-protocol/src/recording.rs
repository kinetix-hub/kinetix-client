// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A session kept to be used again without a server: what came, and when.

use std::io::{Result, Write};

use crate::bytes::Input;

/// Changes when the format does, so that an old file is refused instead of read wrong.
const MARK: &[u8] = b"kinetix session 1\n";

pub struct Recorder<W>(W);

impl<W: Write> Recorder<W> {
    pub fn new(mut output: W) -> Result<Self> {
        output.write_all(MARK)?;
        Ok(Self(output))
    }

    /// `at` are the milliseconds since the start.
    pub fn add(&mut self, at: u32, messages: &[u8]) -> Result<()> {
        let size = u32::try_from(messages.len()).unwrap_or(u32::MAX);
        self.0.write_all(&at.to_le_bytes())?;
        self.0.write_all(&size.to_le_bytes())?;
        self.0.write_all(messages)?;
        self.0.flush()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recorded<'a> {
    pub at: u32,
    pub messages: &'a [u8],
}

/// The packages of a recording. One that was cut ends in its last whole package.
pub struct Recording<'a>(Input<'a>);

impl<'a> Recording<'a> {
    /// `None` when it is not a recording, or is one of another version.
    pub fn new(bytes: &'a [u8]) -> Option<Self> {
        bytes.strip_prefix(MARK).map(|bytes| Self(Input::new(bytes)))
    }
}

impl<'a> Iterator for Recording<'a> {
    type Item = Recorded<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let at = self.0.u32().ok()?;
        let size = self.0.u32().ok()?;
        Some(Recorded { at, messages: self.0.take(size as usize).ok()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_recorded_comes_back_even_when_cut() {
        let mut bytes = Vec::new();
        let mut recorder = Recorder::new(&mut bytes).unwrap();
        recorder.add(5, &[1, 2, 3]).unwrap();
        recorder.add(70_000, &[]).unwrap();
        let all: Vec<_> = Recording::new(&bytes).unwrap().collect();
        assert_eq!(all, [Recorded { at: 5, messages: &[1, 2, 3] }, Recorded { at: 70_000, messages: &[] }]);
        let whole = |size: usize| Recording::new(&bytes[..size]).map_or(0, Iterator::count);
        assert!((0..bytes.len()).all(|size| whole(size) < 2));
        assert!(Recording::new(b"kinetix session 2\n").is_none());
    }
}
