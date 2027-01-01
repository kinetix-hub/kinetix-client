// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Days and hours as the player reads them, in the clock of this computer.

use jiff::Timestamp;
use jiff::tz::TimeZone;

/// Seconds since 1970.
pub fn moment(at: i64) -> String {
    written(at, "%Y-%m-%d, %H:%M:%S")
}

pub fn day(at: i64) -> String {
    written(at, "%Y-%m-%d")
}

fn written(at: i64, how: &str) -> String {
    Timestamp::from_second(at).unwrap_or_default().to_zoned(TimeZone::system()).strftime(how).to_string()
}
