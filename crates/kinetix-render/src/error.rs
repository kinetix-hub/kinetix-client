// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("no graphics card can be used: {0}")]
    NoAdapter(String),
    #[error("the graphics card refused the program: {0}")]
    Device(String),
    #[error("the window cannot be drawn on: {0}")]
    Surface(String),
    #[error("cannot read the image {path}: {reason}")]
    Image { path: PathBuf, reason: String },
    #[error("the picture could not be read back: {0}")]
    Snapshot(String),
}
