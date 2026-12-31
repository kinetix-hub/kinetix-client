// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Larger than any file written by hand.
const LARGEST_FILE: u64 = 1024 * 1024;
const DEEPEST_FOLDER: usize = 8;

/// The files of a folder and of those inside it, always in the same order.
pub fn list(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    collect(folder, 0, &mut found)?;
    found.sort();
    Ok(found)
}

fn collect(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) -> io::Result<()> {
    if depth > DEEPEST_FOLDER {
        return Ok(());
    }
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, depth + 1, found)?;
        } else {
            found.push(path);
        }
    }
    Ok(())
}

pub fn read(path: &Path) -> io::Result<String> {
    if std::fs::metadata(path)?.len() > LARGEST_FILE {
        return Err(io::Error::other("larger than 1 MB"));
    }
    std::fs::read_to_string(path)
}

/// The name shown in messages: relative to the folder and the same in every system.
pub fn name(folder: &Path, path: &Path) -> Arc<str> {
    path.strip_prefix(folder).unwrap_or(path).to_string_lossy().replace('\\', "/").into()
}
