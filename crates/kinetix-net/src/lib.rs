// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The connections with the site, where the player logs in, and with the server. They live in threads of their own, so they go on while the window is busy.

mod account;
mod link;
mod stream;

pub use account::{Account, Answer, Character, CodeKind, Credentials, Login, SiteError, World};
pub use link::{Ended, Event, Link, Target};
