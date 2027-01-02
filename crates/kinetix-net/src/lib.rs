// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The connections with the site, where the player logs in, with the pictures of the store and with the server. They live in threads of their own, so they go on while the window is busy.

mod account;
mod bulletin;
mod downloads;
mod gallery;
mod link;
mod report;
mod stream;
mod update;

pub use account::{Account, Answer, Character, CodeKind, Credentials, Login, SiteError, World};
pub use bulletin::{Advice, Bulletin, Occasion, Posted};
pub use downloads::{Downloaded, Downloads};
pub use gallery::{Brought, Gallery, Offer};
pub use link::{Ended, Event, Link, Target};
pub use report::ReportSent;
pub use update::{Download, Search, Update, UpdateError, UpdateKey};
