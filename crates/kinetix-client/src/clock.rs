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

/// What is left of a time, in the little room over a picture.
pub fn left_short(seconds: u32) -> String {
    let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86_400);
    match seconds {
        ..60 => format!("{seconds}s"),
        60..600 => format!("{minutes}m{:02}", seconds % 60),
        600..3600 => format!("{minutes}m"),
        3600..36_000 => format!("{hours}h{:02}", minutes % 60),
        36_000..86_400 => format!("{hours}h"),
        // The official client writes the minutes after the days, up to 1439 of them. Hours say it better.
        86_400..864_000 => format!("{days}d{:02}", hours % 24),
        _ => format!("{days}d"),
    }
}

/// Hours and minutes, as in a clock.
pub fn hours(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 3600, seconds / 60 % 60)
}

pub fn left(seconds: u32) -> String {
    let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86_400);
    match seconds {
        ..60 => format!("{seconds}s"),
        60..3600 => format!("{minutes}min {}s", seconds % 60),
        3600..86_400 => format!("{hours}h {}min", minutes % 60),
        _ => format!("{days}d {}h {}min", hours % 24, minutes % 60),
    }
}

fn written(at: i64, how: &str) -> String {
    Timestamp::from_second(at).unwrap_or_default().to_zoned(TimeZone::system()).strftime(how).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_is_written_with_few_letters() {
        let short = [0, 59, 65, 600, 3_660, 36_000, 90_000, 864_000].map(left_short);
        assert_eq!(short, ["0s", "59s", "1m05", "10m", "1h01", "10h", "1d01", "10d"]);
        let long = [59, 65, 3_660, 90_060].map(left);
        assert_eq!(long, ["59s", "1min 5s", "1h 1min", "1d 1h 1min"]);
    }
}
