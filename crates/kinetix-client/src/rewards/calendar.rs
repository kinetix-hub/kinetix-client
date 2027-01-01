// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The calendar of the anniversary: a gift for each day, which has to be taken in time.

use jiff::ToSpan;
use jiff::civil::{Date, date};
use kinetix_protocol::{Calendar, CalendarDay, CalendarGift, CalendarState};
use kinetix_ui::{Interface, Value};

pub const MONTH: &str = "reward-month";
pub const CALENDAR: &str = "reward-calendar";
/// The official client writes the names of the days itself, from this one on.
const FIRST_DAY: Date = date(2026, 12, 1);
/// How many days later the gifts are gone.
const DAYS_TO_TAKE: i64 = 8;
/// From how many gifts there is a special one.
const GOAL: usize = 30;
/// How wide the bar is, as `.month-track` of the window.
const TRACK: usize = 537;
/// How many gifts of a day are written.
const LINES: usize = 5;
/// The picture of each kind of gift, and the one for when there is more than one.
const PICTURES: [u32; 14] = [6, 1, 0, 9, 3, 4, 8, 12, 14, 7, 5, 11, 10, 13];
const MANY: u32 = 2;
const WILDCARDS: u8 = 2;

/// What has to be asked before a gift is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taking {
    Free,
    /// So many of the cards are too many.
    Loses(u64),
    Replaces,
}

/// `None` when the day cannot be taken.
pub fn question(calendar: &Calendar, day: usize, owned: u64) -> Option<Taking> {
    let day = calendar.days.get(day).filter(|day| day.state == CalendarState::Open)?;
    let cards = day.gifts.iter().filter(|gift| gift.kind == WILDCARDS && !gift.is_percent);
    let cards: u64 = cards.map(|gift| u64::from(gift.amount)).sum();
    let lost = owned.saturating_add(cards).saturating_sub(calendar.most_wildcards.into());
    Some(match (cards > 0 && lost > 0, day.replaces) {
        (true, _) => Taking::Loses(lost),
        (_, true) => Taking::Replaces,
        _ => Taking::Free,
    })
}

fn name(place: usize, pads: bool, interface: &Interface) -> String {
    let day = FIRST_DAY.saturating_add((place as i64).days());
    let number = if pads { format!("{:02}", day.day()) } else { day.day().to_string() };
    let month = interface.translate(&format!("rewards.months.{}", day.month()), &[]);
    interface.translate("rewards.calendar.day", &[("month", month.into()), ("day", number.into())])
}

fn amount(gift: &CalendarGift) -> String {
    match (gift.is_percent, gift.amount % 10) {
        (true, 0) => format!("+{}%", gift.amount / 10),
        (true, tenths) => format!("+{}.{tenths}%", gift.amount / 10),
        _ => format!("+{} x", gift.amount),
    }
}

fn day(place: usize, day: &CalendarDay, gone: u64, interface: &Interface) -> Value {
    let caption = name(place, true, interface);
    let line = |gift: &CalendarGift| (amount(gift), interface.server_text(&gift.text));
    let lines: Vec<_> = day.gifts.iter().map(line).collect();
    let all: Vec<_> = lines.iter().map(|(amount, text)| format!("{amount} {text}")).collect();
    let is_cut = lines.len() > LINES;
    let amounts = lines.iter().take(LINES).map(|(amount, _)| amount.as_str());
    let widest = amounts.max_by_key(|amount| amount.len()).unwrap_or_default().to_owned();
    let row = |(amount, text): (String, String)| Value::map([("amount", amount.into()), ("text", text.into())]);
    let dots = is_cut.then(|| ("...".to_owned(), "...".to_owned()));
    let rows = lines.into_iter().take(LINES).chain(dots).map(row).collect();
    let picture = match day.gifts.as_slice() {
        [] => None,
        [gift] => PICTURES.get(usize::from(gift.kind)).copied(),
        _ => Some(MANY),
    };
    let (state, button) = match day.state {
        CalendarState::Taken => ("taken", "taken"),
        CalendarState::Missed => ("missed", "missed"),
        CalendarState::Open => ("open", "take"),
        CalendarState::Later => ("later", "take"),
    };
    let edge = match day.state {
        _ if day.is_today => "today",
        CalendarState::Taken => "taken",
        CalendarState::Missed => "missed",
        _ => "",
    };
    let time = day.seconds.filter(|_| matches!(day.state, CalendarState::Open | CalendarState::Later));
    let time = time.map(|seconds| {
        let left = u64::from(seconds).saturating_sub(gone);
        format!("{}h {}min", left / 3600, left / 60 % 60)
    });
    let haste = match (day.state, day.is_today) {
        (CalendarState::Open, true) => "calm",
        (CalendarState::Open, false) => "late",
        _ => "none",
    };
    let hint = if day.state == CalendarState::Later {
        interface.translate("rewards.calendar.not-yet", &[])
    } else {
        String::new()
    };
    Value::map([
        ("place", (place as u32).into()),
        ("caption", caption.as_str().into()),
        ("rows", Value::List(rows)),
        ("widest", widest.into()),
        ("about", if is_cut { format!("{caption}\n{}", all.join("\n")) } else { String::new() }.into()),
        ("picture", picture.map_or(Value::Nil, Value::from)),
        ("state", state.into()),
        ("button", button.into()),
        ("edge", edge.into()),
        ("is-today", day.is_today.into()),
        ("is-open", (day.state == CalendarState::Open).into()),
        ("is-later", (day.state == CalendarState::Later).into()),
        ("is-over", matches!(day.state, CalendarState::Taken | CalendarState::Missed).into()),
        ("time", time.unwrap_or_default().into()),
        ("haste", haste.into()),
        ("hint", hint.into()),
    ])
}

/// Where a number is below the bar.
fn mark(number: usize) -> Value {
    Value::map([
        ("number", number.to_string().into()),
        ("at", Value::Number((number * TRACK / GOAL) as f64)),
        ("is-half", (!(number * TRACK).is_multiple_of(GOAL)).into()),
        ("is-inside", (number != 0 && number != GOAL).into()),
    ])
}

/// `gone` is how many seconds ago it came.
pub fn shown(calendar: &Calendar, gone: u64, interface: &Interface) -> Value {
    let taken = calendar.days.iter().filter(|day| day.state == CalendarState::Taken).count();
    let last = calendar.days.len().saturating_sub(1);
    let end = name(last + DAYS_TO_TAKE as usize, false, interface);
    let hint = if calendar.has_hint {
        interface.translate("rewards.calendar.hint", &[("day", end.into())])
    } else {
        String::new()
    };
    let goal = [("goal", (GOAL as u32).into()), ("day", name(last, false, interface).into())];
    let days = calendar.days.iter().enumerate();
    Value::map([
        ("about", interface.translate("rewards.calendar.about", &goal).into()),
        ("hint", hint.into()),
        ("taken", (taken as u32).into()),
        ("is-full", (taken >= GOAL).into()),
        ("is-short", (taken < 10).into()),
        ("percent", Value::Number((taken as f64 / GOAL as f64 * 100.0).min(100.0))),
        ("marks", Value::List((0..=GOAL).step_by(5).map(mark).collect())),
        ("experience", format!("+{}%", calendar.experience).into()),
        ("days", Value::List(days.map(|(place, one)| day(place, one, gone, interface)).collect())),
    ])
}
