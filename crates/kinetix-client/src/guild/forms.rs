// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The windows with more than one field: the emblem, an event and the terms of a war.

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};
use kinetix_core::outfit_color;
use kinetix_protocol::{GuildEmblem, GuildEvent, GuildRequest, WarOffer};
use kinetix_ui::Value;

use super::known::Known;
use super::shown::emblem;
use super::{CHOICE, DATA, number, put};
use crate::stage::Stage;

/// What the form of a new guild has at first.
pub const FIRST_EMBLEM: GuildEmblem = GuildEmblem { pattern: 2, colors: [87, 79], symbol: 1 };
const COLORS: u8 = 133;
/// The large symbols, which have names and come first.
const FIGURES: [&str; 14] = [
    "lion", "dragon", "wolf", "eagle", "phoenix", "skull", "swords", "axes", "hammer", "crown", "tower", "tree", "sun",
    "moon",
];
const FIRST_FIGURE: u8 = 33;
/// When a new event begins at first: tomorrow, in the evening.
const EVENING: i8 = 20;
const DAY: i64 = 86_400;
const FIRST_DAYS: u64 = 30;
const FIRST_KILLS: u64 = 100;

fn text(stage: &Stage, name: &str) -> String {
    stage.text(&format!("{CHOICE}.{name}")).trim().to_owned()
}

fn byte(stage: &Stage, name: &str) -> u8 {
    u8::try_from(number(stage, name)).unwrap_or_default()
}

pub fn begin_emblem(current: u32, stage: &mut Stage) {
    let GuildEmblem { pattern, colors: [first, second], symbol } = GuildEmblem::of(current).unwrap_or(FIRST_EMBLEM);
    let parts = [("pattern", pattern), ("first", first), ("second", second), ("symbol", symbol)];
    let parts = parts.map(|(name, part)| (name, u32::from(part).into()));
    put(stage, &format!("{CHOICE}.emblem"), Value::map(parts));
}

pub fn chosen_emblem(stage: &Stage) -> GuildEmblem {
    let [pattern, first, second, symbol] =
        ["pattern", "first", "second", "symbol"].map(|name| byte(stage, &format!("emblem.{name}")));
    GuildEmblem { pattern, colors: [first, second], symbol }
}

pub fn show_emblem(stage: &mut Stage) {
    let chosen = chosen_emblem(stage);
    let pattern = |pattern: u8| {
        let shown = emblem(GuildEmblem { pattern, symbol: 0, ..chosen }.number());
        Value::map([("number", u32::from(pattern).into()), ("emblem", shown)])
    };
    let named =
        (FIRST_FIGURE..).zip(FIGURES).map(|(number, name)| (number, Value::from(format!("guild.figures.{name}"))));
    let nameless = (1..FIRST_FIGURE).map(|number| (number, Value::Nil));
    let symbols = std::iter::once((0, "guild.figures.none".into())).chain(named).chain(nameless);
    let symbol = |(number, name): (u8, Value)| {
        let cell = number.checked_sub(1).map_or(Value::Nil, |cell| u32::from(cell).into());
        Value::map([("number", u32::from(number).into()), ("cell", cell), ("name", name)])
    };
    let color = |number: u8| {
        let [red, green, blue] = outfit_color(number);
        let shown = format!("#{red:02x}{green:02x}{blue:02x}");
        Value::map([("number", u32::from(number).into()), ("color", shown.into())])
    };
    let shown = Value::map([
        ("chosen", emblem(chosen.number())),
        ("patterns", Value::List((1..=GuildEmblem::PATTERNS).map(pattern).collect())),
        ("symbols", Value::List(symbols.map(symbol).collect())),
        ("colors", Value::List((0..COLORS).map(color).collect())),
    ]);
    put(stage, &format!("{DATA}.emblem"), shown);
}

fn here(seconds: i64) -> Zoned {
    Timestamp::from_second(seconds).unwrap_or_default().to_zoned(TimeZone::system())
}

pub fn begin_event(event: Option<&GuildEvent>, known: &Known, stage: &mut Stage) {
    let tomorrow = here(known.now()).checked_add(1.day()).unwrap_or_else(|_| here(known.now()));
    let at = event.map(|event| here(i64::try_from(event.starts_at).unwrap_or_default()));
    let (hour, minute) = at.as_ref().map_or((EVENING, 0), |at| (at.hour(), at.minute()));
    let at = at.unwrap_or(tomorrow);
    let small = |number: i8| Value::Number(number.into());
    let text = |of: fn(&GuildEvent) -> &str| Value::from(event.map_or("", of));
    let fields = [
        ("title", text(|event| &event.title)),
        ("text", text(|event| &event.text)),
        ("is-public", event.is_some_and(|event| event.is_public).into()),
        ("year", Value::Number(at.year().into())),
        ("month", small(at.month())),
        ("day", small(at.day())),
        ("hour", small(hour)),
        ("minute", small(minute)),
    ];
    put(stage, &format!("{CHOICE}.event"), Value::map(fields));
}

/// When it begins, or why it cannot.
fn event_time(event: Option<&GuildEvent>, known: &Known, stage: &Stage) -> Result<i64, &'static str> {
    let small = |name: &str| i8::try_from(number(stage, &format!("event.{name}"))).unwrap_or(-1);
    let year = i16::try_from(number(stage, "event.year")).unwrap_or(-1);
    let at =
        Date::new(year, small("month"), small("day")).ok().zip(Time::new(small("hour"), small("minute"), 0, 0).ok());
    let at = at.and_then(|(date, time)| date.to_datetime(time).to_zoned(TimeZone::system()).ok());
    let at = at.ok_or("no-such-day")?.timestamp().as_second();
    // One that is changed may keep its time, also after it began.
    let kept = event.and_then(|event| i64::try_from(event.starts_at).ok()).filter(|kept| kept / 60 == at / 60);
    if let Some(kept) = kept {
        return Ok(kept);
    }
    let latest = i64::try_from(known.rule("event-days")).unwrap_or_default().saturating_mul(DAY);
    match at.saturating_sub(known.now()) {
        ..=0 => Err("time-over"),
        left if left > latest => Err("too-far"),
        _ => Ok(at),
    }
}

pub fn show_event(event: Option<&GuildEvent>, known: &Known, stage: &mut Stage) {
    let at = event_time(event, known, stage);
    let why = at.err().or_else(|| text(stage, "event.title").is_empty().then_some("event-title"));
    let (until, count, minutes) = match at.map(|at| at.saturating_sub(known.now())) {
        Err(_) => (None, 0, 0),
        Ok(..=0) => (Some("begun"), 0, 0),
        Ok(left) if left < DAY => (Some("in-hours"), left / 3600, left % 3600 / 60),
        Ok(left) => (Some("in-days"), left / DAY, 0),
    };
    let shown = Value::map([
        ("is-change", event.is_some().into()),
        ("why", key("why", why)),
        ("until", key("until", until)),
        ("count", Value::Number(count as f64)),
        ("minutes", Value::Number(minutes as f64)),
    ]);
    put(stage, &format!("{DATA}.event"), shown);
}

/// The key of a text about it, if there is something to say.
pub fn key(area: &str, name: Option<&str>) -> Value {
    name.map_or(Value::Nil, |name| format!("guild.{area}.{name}").into())
}

pub fn event_request(event: Option<&GuildEvent>, known: &Known, stage: &Stage) -> Option<GuildRequest> {
    let at = u64::try_from(event_time(event, known, stage).ok()?).ok()?;
    let title = Some(text(stage, "event.title")).filter(|title| !title.is_empty())?;
    let request =
        event.map_or_else(|| GuildRequest::new("announce"), |event| GuildRequest::new("change-event").number(event.id));
    let is_public = stage.is_true(&format!("{CHOICE}.event.is-public"));
    Some(request.number(at).flag(is_public).text(&title).text(&text(stage, "event.text")))
}

pub fn begin_war(offer: Option<&WarOffer>, enemy: &str, known: &Known, stage: &mut Stage) {
    let first = |name: &str, first: u64| {
        first.min(known.rule(&format!("maximum-{name}"))).max(known.rule(&format!("minimum-{name}"))) as f64
    };
    let fields = [
        ("enemy", enemy.into()),
        ("days", offer.map_or_else(|| first("days", FIRST_DAYS), |offer| offer.days.into()).into()),
        ("kills", offer.map_or_else(|| first("kills", FIRST_KILLS), |offer| offer.limit.into()).into()),
        ("fee", Value::Number(offer.map_or(0, |offer| offer.fee) as f64)),
        ("enemy-fee", Value::Number(offer.map_or(0, |offer| offer.enemy_fee) as f64)),
        ("comment", offer.map_or("", |offer| &offer.comment).into()),
    ];
    put(stage, &format!("{CHOICE}.war"), Value::map(fields));
}

pub fn show_war(offer: Option<&WarOffer>, stage: &mut Stage) {
    let why = text(stage, "war.enemy").is_empty().then_some("no-enemy");
    put(stage, &format!("{DATA}.war"), Value::map([("is-answer", offer.is_some().into()), ("why", key("why", why))]));
}

pub fn war_request(offer: Option<&WarOffer>, stage: &Stage) -> Option<GuildRequest> {
    let enemy = Some(text(stage, "war.enemy")).filter(|enemy| !enemy.is_empty())?;
    let request = offer.map_or_else(
        || GuildRequest::new("declare-war").text(&enemy),
        |offer| GuildRequest::new("change-terms").number(offer.id),
    );
    let gold = |name: &str| stage.number(&format!("{CHOICE}.war.{name}")).unwrap_or_default().max(0.0) as u64;
    Some(
        request
            .number(number(stage, "war.days"))
            .number(number(stage, "war.kills"))
            .number(gold("fee"))
            .number(gold("enemy-fee"))
            .text(&text(stage, "war.comment")),
    )
}
