// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The events of the server: which ones are on, which ones come next, and the months of the window.

use kinetix_net::Occasion;
use kinetix_ui::{Interface, Value};

use crate::clock;

/// How many months after this one can be seen. The ones before it cannot.
pub const LAST_MONTH: u32 = 11;
const DAYS: usize = 7;
const WEEKS: usize = 6;
/// The room for the days in the window.
const WIDTH: usize = 747;
const HEIGHT: usize = 410;
/// Of a day at the login.
const DAY_HEIGHT: usize = 68;
/// What a day has above its events, a number with its space, a mark with the space around it, and an event.
const TOP: usize = 2;
const NUMBER: usize = 13;
const MARK: usize = 11;
const NARROW: usize = 2;
const LINE: usize = 14;
/// Seconds of a day, whatever its hours are.
const DAY: u32 = 24 * 60 * 60;

type Date = (u32, u32, u32);

struct Entry {
    first: Date,
    last: Date,
    begins: u32,
    ends: u32,
    of: Occasion,
}

#[derive(Default)]
pub struct Calendar {
    entries: Vec<Entry>,
}

/// What is seen of one day.
struct Seen<'a> {
    day: Option<Date>,
    is_in_month: bool,
    is_marked: bool,
    has_line: bool,
    height: usize,
    entries: Vec<&'a Entry>,
}

impl Calendar {
    pub fn new(mut occasions: Vec<Occasion>) -> Self {
        occasions.sort_by(|one, other| (one.priority, &one.name).cmp(&(other.priority, &other.name)));
        let entry = |of: Occasion| {
            let (first, last) = (clock::berlin_day(of.begins), clock::berlin_day(of.ends));
            let save = |(year, month, day): Date| clock::berlin_morning(year, month, day);
            Some(Entry { first, last, begins: save(first)?, ends: save(last)?, of })
        };
        Self { entries: occasions.into_iter().filter_map(entry).collect() }
    }

    fn now(&self, now: u32) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |entry| (entry.begins..entry.ends).contains(&now))
    }

    /// Those of the next day on which something begins.
    fn next(&self, now: u32) -> impl Iterator<Item = &Entry> {
        let at = self.entries.iter().map(|entry| entry.begins).filter(|&at| at > now).min();
        self.entries.iter().filter(move |entry| Some(entry.begins) == at)
    }

    /// Whether something began with the last day of the server.
    /// ASSUMED(15.40): the official client only calls it a new event of today.
    pub fn has_new(&self, now: u32) -> bool {
        self.now(now).any(|entry| now - entry.begins < DAY)
    }

    /// When something begins or ends, or is not new anymore.
    pub fn changes_at(&self, now: u32) -> Option<u32> {
        let times = self.entries.iter().flat_map(|entry| [entry.begins, entry.begins.saturating_add(DAY), entry.ends]);
        times.filter(|&at| at > now).min()
    }

    /// The two columns at the login.
    pub fn columns(&self, now: u32) -> [Value; 2] {
        let column = |entries: Vec<_>, is_on: bool| {
            let day =
                Seen { day: None, is_in_month: is_on, is_marked: is_on, has_line: is_on, height: DAY_HEIGHT, entries };
            day.show(112)
        };
        [column(self.now(now).collect(), true), column(self.next(now).collect(), false)]
    }

    /// A month of the window, so many after the one of now.
    pub fn month(&self, now: u32, after: u32, interface: &Interface) -> Value {
        let (year, month, _) = clock::berlin_day(now);
        let months = year * 12 + month - 1 + after;
        let (year, month) = (months / 12, months % 12 + 1);
        let days = clock::weeks_of(year, month);
        let weeks = days.chunks(DAYS).zip(parts(HEIGHT, WEEKS)).map(|(days, height)| {
            let day = |(at, (day, width)): (usize, (&Date, usize))| {
                let entries = self.entries.iter().filter(|entry| (entry.first..=entry.last).contains(day));
                let seen = Seen {
                    day: Some(*day),
                    is_in_month: day.1 == month,
                    // The official client means to mark the day of today, but compares its noon with its beginning.
                    is_marked: false,
                    has_line: at + 1 < DAYS,
                    height,
                    entries: entries.collect(),
                };
                seen.show(width)
            };
            let days = days.iter().zip(parts(WIDTH, DAYS)).enumerate().map(day).collect();
            Value::map([("height", number(height)), ("days", Value::List(days))])
        });
        let name = interface.translate(&format!("calendar.months.{month}"), &[]);
        let caption = interface
            .translate("calendar.month", &[("month", name.into()), ("year", f64::from(year).to_string().into())]);
        let names = parts(WIDTH, DAYS).enumerate().map(|(at, width)| {
            let name = interface.translate(&format!("calendar.days.{}", at + 1), &[]);
            Value::map([("name", name.into()), ("width", number(width)), ("line", (at + 1 < DAYS).into())])
        });
        Value::map([
            ("caption", caption.into()),
            ("is-first", (after == 0).into()),
            ("is-last", (after >= LAST_MONTH).into()),
            ("time", clock::in_berlin(now).into()),
            ("names", Value::List(names.collect())),
            ("weeks", Value::List(weeks.collect())),
        ])
    }
}

/// How a room is shared: what is left over goes to the first ones, one by one.
fn parts(room: usize, count: usize) -> impl Iterator<Item = usize> {
    (0..count).map(move |at| room / count + usize::from(at < room % count))
}

fn number(of: usize) -> Value {
    Value::Number(of as f64)
}

/// What is told about the events of a day.
fn told<'a>(entries: impl Iterator<Item = &'a Entry>) -> String {
    let lines: Vec<_> = entries.map(|entry| format!("{}:\n{}", entry.of.name, entry.of.about)).collect();
    lines.join("\n\n")
}

impl Seen<'_> {
    fn show(&self, width: usize) -> Value {
        // The ones with a mark are only a picture, one for all the events of its kind.
        let mut kinds: Vec<u32> = self.entries.iter().filter_map(|entry| entry.of.mark).collect();
        kinds.sort_unstable();
        kinds.dedup();
        let marks = kinds.into_iter().filter_map(|kind| {
            let name = match kind {
                0 => "season",
                1 => "reward",
                _ => return None,
            };
            let about = told(self.entries.iter().copied().filter(|entry| entry.of.mark == Some(kind)));
            Some(Value::map([("name", name.into()), ("about", about.into())]))
        });
        let marks: Vec<Value> = marks.collect();
        let above = match (self.day, marks.is_empty()) {
            (Some(_), _) => NUMBER + NARROW,
            (None, false) => MARK + NARROW,
            (None, true) => 0,
        };
        let fit = (self.height + NARROW).saturating_sub(TOP + above) / (LINE + NARROW);
        let lines = || self.entries.iter().copied().filter(|entry| entry.of.mark.is_none());
        let line = |entry: &Entry| {
            let is_edge = self.day.is_some_and(|day| day == entry.first || day == entry.last);
            let color = if self.is_in_month { &entry.of.color } else { &entry.of.color_away };
            let text = format!("{}{}", if is_edge { "*" } else { "" }, entry.of.name);
            Value::map([("text", text.into()), ("color", color.clone().into())])
        };
        let kind = match (self.is_marked, self.is_in_month) {
            (true, _) => "marked",
            (false, true) => "near",
            (false, false) => "away",
        };
        Value::map([
            ("width", number(width)),
            ("kind", kind.into()),
            ("line", self.has_line.into()),
            ("number", self.day.map_or_else(String::new, |(_, _, day)| day.to_string()).into()),
            ("has-top", (above > 0).into()),
            ("is-alone", self.day.is_none().into()),
            ("marks", Value::List(marks)),
            ("about", told(lines()).into()),
            ("events", Value::List(lines().take(fit).map(line).collect())),
        ])
    }
}
