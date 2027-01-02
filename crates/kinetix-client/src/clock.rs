// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Days and hours as the player reads them, in the clock of this computer.

use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned, civil};

/// Where the official server is, whose hours the houses are told in.
const BERLIN: &str = "Europe/Berlin";
/// When its day begins.
const SERVER_SAVE: i8 = 10;

/// Seconds since 1970.
pub fn now() -> u32 {
    Timestamp::now().as_second().try_into().unwrap_or(u32::MAX)
}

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

/// The same without the seconds.
pub fn left_minutes(seconds: u32) -> String {
    let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86_400);
    match minutes {
        ..60 => format!("{minutes}min"),
        60..=1440 => format!("{hours}h {}min", minutes % 60),
        _ => format!("{days}d {}h {}min", hours % 24, minutes % 60),
    }
}

fn to_berlin(at: u32) -> Zoned {
    let at = Timestamp::from_second(at.into()).unwrap_or_default();
    at.in_tz(BERLIN).unwrap_or_else(|_| at.to_zoned(TimeZone::UTC))
}

/// The day and the hour of Berlin, with the name of its time.
pub fn in_berlin(at: u32) -> String {
    to_berlin(at).strftime("%Y-%m-%d, %H:%M %Z").to_string()
}

/// The same with fewer letters, where there is no room. `month` tells the name of a month, from 1.
pub fn in_berlin_short(at: u32, month: impl Fn(i8) -> String) -> String {
    let at = to_berlin(at);
    format!("{} {}", month(at.month()), at.strftime("%d, %H:%M %Z"))
}

/// The year, the month and the day there.
pub fn berlin_day(at: u32) -> (u32, u32, u32) {
    let at = to_berlin(at);
    (at.year().unsigned_abs().into(), at.month().unsigned_abs().into(), at.day().unsigned_abs().into())
}

fn date(year: u32, month: u32, day: u32) -> Option<civil::Date> {
    civil::Date::new(year.try_into().ok()?, month.try_into().ok()?, day.try_into().ok()?).ok()
}

/// How many days a month has.
pub fn days_of(year: u32, month: u32) -> u32 {
    date(year, month, 1).map_or(31, |first| first.days_in_month().unsigned_abs().into())
}

/// The six weeks of a month as a calendar shows them, from Monday. The first is never whole of this month.
/// ASSUMED(15.40): when the month begins on a Monday, the week before it is shown, as the calendar of Qt does.
pub fn weeks_of(year: u32, month: u32) -> Vec<(u32, u32, u32)> {
    let Some(first) = date(year, month, 1) else { return Vec::new() };
    let before = match first.weekday().to_monday_zero_offset() {
        0 => 7,
        days => i64::from(days),
    };
    let day = |days: i64| {
        let day = first.checked_add(jiff::Span::new().days(days - before)).unwrap_or(first);
        (day.year().unsigned_abs().into(), day.month().unsigned_abs().into(), day.day().unsigned_abs().into())
    };
    (0..42).map(day).collect()
}

/// When the server saves on a day.
pub fn berlin_morning(year: u32, month: u32, day: u32) -> Option<u32> {
    let at = date(year, month, day)?.at(SERVER_SAVE, 0, 0, 0).in_tz(BERLIN).ok()?;
    at.timestamp().as_second().try_into().ok()
}

fn to_local(at: u32) -> Zoned {
    Timestamp::from_second(at.into()).unwrap_or_default().to_zoned(TimeZone::system())
}

/// The day of the week, from 1 for Monday, and the hour and the minute.
pub fn of_week(at: u32) -> (i8, i8, i8) {
    let at = to_local(at);
    (at.weekday().to_monday_one_offset(), at.hour(), at.minute())
}

/// The day of the week there, from 1 for Monday.
pub fn of_week_in_berlin(at: u32) -> i8 {
    to_berlin(at).weekday().to_monday_one_offset()
}

/// The next time that the clock tells this hour, which is today or tomorrow.
pub fn next_at(hour: i8, minute: i8, now: u32) -> Option<u32> {
    let today = to_local(now);
    let at = today.with().hour(hour).minute(minute).second(0).subsec_nanosecond(0).build().ok()?;
    let at = if at < today { at.tomorrow().ok()? } else { at };
    at.timestamp().as_second().try_into().ok()
}

fn written(at: i64, how: &str) -> String {
    Timestamp::from_second(at).unwrap_or_default().to_zoned(TimeZone::system()).strftime(how).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_of_berlin_know_the_summer() {
        let (winter, summer) = (berlin_morning(2027, 1, 5).unwrap(), berlin_morning(2027, 7, 5).unwrap());
        assert_eq!([winter, summer].map(in_berlin), ["2027-01-05, 10:00 CET", "2027-07-05, 10:00 CEST"]);
        assert_eq!(in_berlin_short(winter, |month| format!("m{month}")), "m1 05, 10:00 CET");
        assert_eq!(berlin_day(summer), (2027, 7, 5));
        assert_eq!([days_of(2027, 2), days_of(2028, 2), days_of(2027, 13)], [28, 29, 31]);
        assert_eq!(berlin_morning(2027, 2, 30), None);
        let (january, february) = (weeks_of(2027, 1), weeks_of(2027, 2));
        assert_eq!((january[0], january[4], january.len()), ((2026, 12, 28), (2027, 1, 1), 42));
        assert_eq!((february[0], february[7]), ((2027, 1, 25), (2027, 2, 1)));
    }

    #[test]
    fn an_hour_that_passed_is_of_tomorrow() {
        let now = 1_800_000_000;
        let (day, hour, minute) = of_week(now);
        // Half an hour, which every clock of the world goes by, and no day changes its hour in this week.
        let past = next_at(hour, minute, now - 60).unwrap();
        assert!(past <= now && past > now - 60);
        let next = next_at(hour, minute, now + 60).unwrap();
        assert_eq!((next - past, of_week(next)), (86_400, (day % 7 + 1, hour, minute)));
        assert_eq!(next_at(24, 0, now), None);
        assert_eq!(of_week_in_berlin(berlin_morning(2027, 1, 4).unwrap()), 1);
    }

    #[test]
    fn what_is_left_is_written_with_few_letters() {
        let short = [0, 59, 65, 600, 3_660, 36_000, 90_000, 864_000].map(left_short);
        assert_eq!(short, ["0s", "59s", "1m05", "10m", "1h01", "10h", "1d01", "10d"]);
        let long = [59, 65, 3_660, 90_060].map(left);
        assert_eq!(long, ["59s", "1min 5s", "1h 1min", "1d 1h 1min"]);
        let minutes = [59, 65, 72_000, 86_400, 90_060].map(left_minutes);
        assert_eq!(minutes, ["0min", "1min", "20h 0min", "24h 0min", "1d 1h 1min"]);
    }
}
