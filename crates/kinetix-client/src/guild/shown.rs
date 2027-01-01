// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the windows show, with the days and the names already as they are read.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use kinetix_core::outfit_color;
use kinetix_protocol::{
    Candidate, Guild, GuildEmblem, GuildEvent, GuildInvitation, GuildList, GuildNews, GuildPage, GuildRank, GuildWar,
    Member, PastWar, RankGoal, RankLevel, WarOffer,
};
use kinetix_ui::Value;

use super::known::Known;
use super::rights::{Chosen, Deed};

/// By the number that the server gives them, in groups of the same one before and after its promotion.
const VOCATIONS: [&str; 11] = [
    "none",
    "sorcerer",
    "druid",
    "paladin",
    "knight",
    "master-sorcerer",
    "elder-druid",
    "royal-paladin",
    "elite-knight",
    "monk",
    "exalted-monk",
];
/// The picture of each kind of news, from 1. The texts are in `guild.news`.
const NEWS: [&str; 43] = [
    "flag",
    "plus",
    "minus",
    "minus",
    "letter",
    "no",
    "no",
    "letter",
    "no",
    "no",
    "up",
    "down",
    "pencil",
    "deposit",
    "coins",
    "plus",
    "pencil",
    "no",
    "leader",
    "sword",
    "yes",
    "no",
    "no",
    "sword",
    "yes",
    "skull",
    "peace",
    "hourglass",
    "pencil",
    "yes",
    "no",
    "coins",
    "coins",
    "deposit",
    "skull",
    "peace",
    "hourglass",
    "calendar",
    "pencil",
    "no",
    "up",
    "hourglass",
    "hourglass",
];
const RESULTS: [&str; 3] = ["draw", "won", "lost"];
const ENDS: [&str; 5] = ["unknown", "kills", "time", "surrender", "disbanded"];

pub fn list<T>(all: &[T], row: impl FnMut(&T) -> Value) -> Value {
    Value::List(all.iter().map(row).collect())
}

fn money(gold: u64) -> Value {
    Value::Number(gold as f64)
}

fn written(at: u64, how: &str) -> Value {
    let Some(at) = i64::try_from(at).ok().filter(|at| *at > 0) else { return Value::Nil };
    Timestamp::from_second(at).map_or(Value::Nil, |at| at.to_zoned(TimeZone::system()).strftime(how).to_string().into())
}

fn day(at: u64) -> Value {
    written(at, "%Y-%m-%d")
}

fn moment(at: u64) -> Value {
    written(at, "%Y-%m-%d %H:%M")
}

fn color([red, green, blue]: [u8; 3]) -> Value {
    format!("#{red:02x}{green:02x}{blue:02x}").into()
}

/// The parts of the picture, one over the other. Nothing for a guild without one.
pub fn emblem(number: u32) -> Value {
    let Some(GuildEmblem { pattern, colors: [first, second], symbol }) = GuildEmblem::of(number) else {
        return Value::Nil;
    };
    let cell = |number: u8| number.checked_sub(1).map_or(Value::Nil, |cell| u32::from(cell).into());
    Value::map([
        ("ground", color(outfit_color(first))),
        ("tint", color(outfit_color(second))),
        ("pattern", cell(pattern)),
        ("symbol", cell(symbol)),
    ])
}

fn mark(level: RankLevel) -> Value {
    match level {
        RankLevel::Member => "member",
        RankLevel::ViceLeader => "vice",
        RankLevel::Leader => "leader",
    }
    .into()
}

fn status(guild: &Guild) -> Value {
    match (guild.is_active, guild.ends_at > 0) {
        (true, true) => "lacking",
        (true, false) => "active",
        (false, _) => "forming",
    }
    .into()
}

/// A list without pages.
pub fn whole<T>(all: &[T], row: impl FnMut(&T) -> Value) -> Value {
    Value::map([("rows", list(all, row)), ("is-empty", all.is_empty().into())])
}

/// A list with its pages, which the player counts from 1.
pub fn paged<T>(all: Option<&GuildList<T>>, row: impl FnMut(&T) -> Value) -> Value {
    let Some(all) = all else { return Value::Nil };
    Value::map([
        ("rows", list(&all.entries, row)),
        ("page", (all.page.saturating_add(1)).into()),
        ("pages", all.pages.into()),
        ("last", all.pages.saturating_sub(1).into()),
        ("has-pages", (all.pages > 1).into()),
        ("total", all.total.into()),
        ("is-empty", all.entries.is_empty().into()),
    ])
}

pub fn guild(guild: &Guild) -> Value {
    Value::map([
        ("number", guild.id.into()),
        ("name", guild.name.as_str().into()),
        ("emblem", emblem(guild.emblem)),
        ("founded", day(guild.founded_at)),
        ("status", status(guild)),
        ("members", guild.members.into()),
        ("online", guild.online.into()),
        ("takes-applications", guild.takes_applications.into()),
    ])
}

pub fn page(page: &GuildPage) -> Value {
    let Value::Map(mut parts) = guild(&page.guild) else { return Value::Nil };
    let texts = [("leader", page.leader.as_str()), ("description", &page.description)];
    parts.extend(texts.map(|(name, text)| (name.to_owned(), text.into())));
    parts.insert("hall".into(), page.hall.as_deref().map_or(Value::Nil, Value::from));
    Value::Map(parts)
}

pub fn invitation(one: &GuildInvitation) -> Value {
    Value::map([
        ("number", one.guild.into()),
        ("name", one.name.as_str().into()),
        ("emblem", emblem(one.emblem)),
        ("at", day(one.at)),
        ("refused", day(one.refused_at)),
        ("message", one.message.as_str().into()),
    ])
}

pub fn candidate(one: &Candidate) -> Value {
    let vocation = VOCATIONS.get(usize::from(one.vocation)).copied().unwrap_or_default();
    Value::map([
        ("number", one.id.into()),
        ("name", one.name.as_str().into()),
        ("vocation", vocation.into()),
        ("level", one.level.into()),
        ("is-online", one.is_online.into()),
        ("at", day(one.at)),
        ("message", one.message.as_str().into()),
    ])
}

fn note(is: bool, name: &str) -> Value {
    if is { format!("guild.notes.{name}").into() } else { Value::Nil }
}

/// With what can be done with each one, for its menu.
pub fn member(one: &Member, known: &Known) -> Value {
    let Value::Map(mut parts) = candidate(&one.who) else { return Value::Nil };
    let may = [Deed::GiveRank, Deed::GiveTitle, Deed::Hold, Deed::Exclude, Deed::PassLeadership];
    let may = may.map(|deed| (deed.name(), known.why_not_member(deed, Some(one)).is_none().into()));
    let does_not_count = one.level != RankLevel::Member && known.rule("premium") == 1 && !one.is_premium;
    let others = [
        ("mark", mark(one.level)),
        ("rank", one.rank_name.as_str().into()),
        ("title", one.title.as_str().into()),
        ("leaves", day(one.leaves_at)),
        ("is-leaving", (one.leaves_at > 0).into()),
        // Lines of what is told about somebody, as keys of texts.
        ("leaving", note(one.leaves_at > 0, "leaving")),
        ("held", note(one.is_held, "held")),
        ("lacking", note(does_not_count, "lacking")),
        ("may", Value::map(may)),
    ];
    parts.extend(others.map(|(name, value)| (name.to_owned(), value)));
    Value::Map(parts)
}

pub fn rank((place, one): (usize, &GuildRank)) -> Value {
    let (goal, amount) = match one.goal {
        RankGoal::Days(amount) => ("days", amount),
        RankGoal::Level(amount) => ("level", amount),
        RankGoal::AchievementPoints(amount) => ("points", amount),
        RankGoal::Never => ("never", 0),
    };
    Value::map([
        ("number", one.id.into()),
        ("place", (place as u32).saturating_add(1).into()),
        ("mark", mark(one.level)),
        ("name", one.name.as_str().into()),
        ("goal", if one.level == RankLevel::Member { goal } else { "never" }.into()),
        ("amount", amount.into()),
        ("members", one.members.into()),
    ])
}

pub fn news(one: &GuildNews) -> Value {
    let picture = usize::try_from(one.kind).ok().and_then(|kind| NEWS.get(kind.checked_sub(1)?));
    Value::map([
        ("mark", picture.copied().map_or(Value::Nil, Value::from)),
        ("at", moment(one.at)),
        // One that this client does not know yet.
        ("kind", if picture.is_some() { one.kind } else { 0 }.into()),
        ("who", one.who.as_str().into()),
        ("whom", one.whom.as_str().into()),
        ("gold", money(one.gold)),
        ("detail", one.detail.as_str().into()),
    ])
}

pub fn event(one: &GuildEvent, known: &Known) -> Value {
    Value::map([
        ("number", one.id.into()),
        ("has-begun", known.has_begun(one).into()),
        ("at", moment(one.starts_at)),
        ("title", one.title.as_str().into()),
        ("guild", one.guild_name.as_str().into()),
        ("is-public", one.is_public.into()),
        ("by", one.by.as_str().into()),
        ("text", one.text.as_str().into()),
    ])
}

pub fn war(one: &GuildWar) -> Value {
    Value::map([
        ("number", one.id.into()),
        ("name", one.name.as_str().into()),
        ("emblem", emblem(one.emblem)),
        ("score", format!("{} : {}", one.kills, one.deaths).into()),
        ("limit", one.limit.into()),
        ("ends", moment(one.ends_at)),
        ("fee", money(one.fee)),
        ("enemy-fee", money(one.enemy_fee)),
    ])
}

pub fn offer(one: &WarOffer) -> Value {
    let status = match (one.is_accepted, one.is_own_turn) {
        (true, _) => "accepted",
        (false, true) => "waits-for-us",
        (false, false) => "waits-for-them",
    };
    Value::map([
        ("number", one.id.into()),
        ("name", one.name.as_str().into()),
        ("emblem", emblem(one.emblem)),
        ("days", one.days.into()),
        ("limit", one.limit.into()),
        ("fee", money(one.fee)),
        ("enemy-fee", money(one.enemy_fee)),
        ("status", status.into()),
        ("comment", one.comment.replace('\n', " ").into()),
    ])
}

pub fn past_war(one: &PastWar) -> Value {
    let name = |names: &[&'static str], number: u32| {
        let name = usize::try_from(number).ok().and_then(|number| names.get(number));
        Value::from(name.or(names.first()).copied().unwrap_or_default())
    };
    Value::map([
        ("name", one.name.as_str().into()),
        ("score", format!("{} : {}", one.kills, one.deaths).into()),
        ("result", name(&RESULTS, one.result)),
        ("how", name(&ENDS, one.how)),
        ("prize", money(one.prize)),
        ("from", day(one.started_at)),
        ("until", day(one.ended_at)),
    ])
}

/// The place of the character in its guild, and how the guild is.
pub fn own(known: &Known, chosen: Chosen) -> Value {
    let Some(joined) = known.joined() else { return Value::Nil };
    let rank = known.place_of(joined.rank).and_then(|place| joined.ranks.get(place));
    let next = known.next_event();
    let comment = chosen.offer(known).map(|offer| offer.comment.replace('\n', " "));
    Value::map([
        ("page", page(&joined.page)),
        ("motto", joined.motto.as_str().into()),
        ("gold", money(joined.gold)),
        ("rank", rank.map_or("", |rank| &rank.name).into()),
        ("mark", mark(joined.level)),
        ("title", joined.title.as_str().into()),
        ("joined", day(joined.joined_at)),
        ("wars", joined.wars.into()),
        ("applicants", joined.applicants.into()),
        ("next-event", next.map_or(Value::Nil, |next| event(next, known))),
        ("standing", standing(known)),
        ("may-vote", (joined.is_electing && joined.level == RankLevel::ViceLeader).into()),
        ("offer-comment", comment.map_or(Value::Nil, Value::from)),
    ])
}

/// What the leadership lacks, in lines.
fn standing(known: &Known) -> Value {
    let Some(joined) = known.joined() else { return Value::Nil };
    let (guild, needed) = (&joined.page.guild, known.rule("vice-leaders"));
    let line = |name: &str| {
        Value::map([
            ("key", format!("guild.standing.{name}").into()),
            ("has", joined.officers.into()),
            ("needed", Value::Number(needed as f64)),
            ("all", Value::Number(needed.saturating_add(1) as f64)),
            ("at", moment(guild.ends_at)),
        ])
    };
    let mut lines = Vec::new();
    match (joined.is_electing, guild.ends_at > 0) {
        (true, ends) => {
            lines.push("electing");
            lines.extend(ends.then_some("election-ends"));
        }
        (false, ends) => {
            lines.push(if needed > 0 { "officers" } else { "no-need" });
            lines.extend(ends.then_some(if guild.is_active { "lacking" } else { "forming" }));
        }
    }
    lines.extend(joined.is_closed_by_war.then_some("closed-by-war"));
    list(&lines, |name| line(name))
}
