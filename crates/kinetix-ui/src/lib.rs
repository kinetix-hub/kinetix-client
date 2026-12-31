// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The interface engine: markup, styles, layout and input. Knows nothing about the game.

mod error;
mod expression;
mod files;
mod library;
mod locale;
mod markup;
mod style;
mod tree;
mod value;

pub use error::UiError;
pub use library::Library;
pub use locale::Locale;
pub use style::Cursor;
pub use tree::{EVENTS, Event, Interface, Key, Keyboard};
pub use value::{Store, Value};
