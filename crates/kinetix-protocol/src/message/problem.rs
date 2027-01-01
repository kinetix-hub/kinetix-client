// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What can be wrong with a message.

use thiserror::Error;

use crate::bytes::ReadError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageProblem {
    #[error("it is not known")]
    Unknown,
    #[error(transparent)]
    Short(#[from] ReadError),
    #[error("the files of the game have no item {0}")]
    NoItem(u16),
    #[error("{what} cannot be {value}")]
    Value { what: &'static str, value: u16 },
    #[error("the map has not come yet")]
    NoMap,
}

/// The session cannot go on after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("message {code:#04x} at byte {at}, after {before:#04x}: {problem}")]
pub struct MessageError {
    pub code: u8,
    /// Where it begins in the package.
    pub at: usize,
    /// The one before it, which may be the one that was read wrong. Zero when it is the first.
    pub before: u8,
    pub problem: MessageProblem,
}
