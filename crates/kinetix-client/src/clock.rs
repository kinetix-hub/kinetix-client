// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Days and hours as the player reads them, in the clock of this computer.

use jiff::Timestamp;
use jiff::tz::TimeZone;

/// Seconds since 1970.
// ASSUMED(15.40): the official client writes it as the computer is set to.
pub fn moment(at: i64) -> String {
    written(at, "%Y-%m-%d, %H:%M:%S")
}

fn written(at: i64, how: &str) -> String {
    Timestamp::from_second(at).unwrap_or_default().to_zoned(TimeZone::system()).strftime(how).to_string()
}
