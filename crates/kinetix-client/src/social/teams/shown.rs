// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the two pages about teams show.

use kinetix_protocol::{ListedTeam, TeamMember, TeamStatus, TeamTerms};
use kinetix_ui::Value;

use super::choice::{CALLINGS, Clock, calling_of, callings};
use super::goals::{self, Named};
use super::{ASSEMBLE, DATA, JOIN, Teams, own_name};
use crate::clock;
use crate::game::Game;
use crate::stage::Stage;

fn text(stage: &Stage, name: &str) -> String {
    stage.interface.translate(&format!("social.teams.{name}"), &[])
}

fn status_name(status: TeamStatus) -> &'static str {
    match status {
        TeamStatus::Outside => "outside",
        TeamStatus::Pending => "pending",
        TeamStatus::Invited => "invited",
        TeamStatus::Accepted => "accepted",
        TeamStatus::Rejected => "rejected",
    }
}

/// Who waits for an answer comes first, and what has nothing to do with the player last.
// ASSUMED(15.40): the order of these is known, and not which of its two ends comes first.
fn rank(status: TeamStatus) -> u8 {
    match status {
        TeamStatus::Pending => 0,
        TeamStatus::Invited => 1,
        TeamStatus::Accepted => 2,
        TeamStatus::Rejected => 3,
        TeamStatus::Outside => 4,
    }
}

pub fn show(teams: &Teams, game: &Game, stage: &mut Stage) {
    let own = own_name(game);
    let why_not = if teams.has_premium { Value::Nil } else { text(stage, "none-false").into() };
    let shown = [
        ("why-not", why_not),
        ("premium", teams.has_premium.into()),
        ("in-party", teams.in_party.into()),
        (JOIN, join(teams, own, game, stage)),
        (ASSEMBLE, assemble(teams, own, game, stage)),
    ];
    for (name, value) in shown {
        stage.change(&format!("{DATA}.{name}"), value);
    }
}

/// What may be chosen for a new team. Each one is known by its place among all of them.
pub fn show_goals(teams: &Teams, stage: &mut Stage) {
    let (kinds, words) = &teams.goal_filter;
    let is_seen = |named: &Named| {
        let is_kind = goals::KINDS.iter().zip(kinds).any(|(kind, is_marked)| *is_marked && *kind == named.kind);
        is_kind && named.has(words, "")
    };
    let seen = teams.goals.iter().enumerate().filter(|(_, (_, named))| is_seen(named));
    let row = |(place, (_, named)): (usize, &(_, Named))| {
        let number = [("number", Value::Number(place as f64))];
        Value::map(number.into_iter().chain(named.shown()))
    };
    stage.change(&format!("{DATA}.goals"), Value::List(seen.map(row).collect()));
}

/// The day and the hour of a clock, here and where the server is.
fn day(clock: &Clock, stage: &Stage) -> Value {
    let Some(at) = clock.at else {
        let none = text(stage, "no-time");
        return Value::map([("here", none.as_str().into()), ("server", none.into())]);
    };
    let here = format!("{} {}", weekday(clock::of_week(at).0, stage), clock::day(at.into()));
    Value::map([("here", here.into()), ("server", in_server(at, stage).into())])
}

fn weekday(day: i8, stage: &Stage) -> String {
    text(stage, &format!("days.{day}"))
}

fn in_server(at: u32, stage: &Stage) -> String {
    format!("{} {}", weekday(clock::of_week_in_berlin(at), stage), clock::in_berlin(at))
}

fn join(teams: &Teams, own: Option<&str>, game: &Game, stage: &Stage) -> Value {
    let named = |team: &ListedTeam| goals::name(team.terms.goal, game, stage);
    let filter = &teams.filter;
    let mut seen: Vec<_> = teams.listed.iter().map(|team| (named(team), team)).collect();
    seen.retain(|(goal, team)| {
        goal.has(&filter.words, &team.name) && filter.lets(&team.terms, goal.kind, &teams.sought_at)
    });
    seen.sort_by_cached_key(|(goal, team)| {
        (rank(team.status), goal.order(), team.terms.starts.unwrap_or_default(), team.name.to_lowercase())
    });
    let rows = seen.iter().map(|(goal, team)| listed(team, goal, own, stage));
    Value::map([
        ("rows", Value::List(rows.collect())),
        ("is-empty", teams.listed.is_empty().into()),
        ("day", day(&teams.sought_at, stage)),
    ])
}

fn listed(team: &ListedTeam, goal: &Named, own: Option<&str>, stage: &Stage) -> Value {
    let terms = &team.terms;
    let leads = own == Some(&*team.name);
    let (starts, hint) = match terms.starts {
        None => (text(stage, "at-once"), Value::Nil),
        Some(at) => {
            let (day, hour, minute) = clock::of_week(at);
            let here = format!("{} {}, {hour:02}:{minute:02}", weekday(day, stage), clock::day(at.into()));
            let words = [("here", here.into()), ("server", in_server(at, stage).into())];
            let hint = stage.interface.translate("social.teams.both-times", &words);
            (format!("{} {hour:02}:{minute:02}", weekday(day, stage)), hint.into())
        }
    };
    let taken = terms.places.unwrap_or_default();
    let size = terms.size.map_or_else(|| taken.to_string(), |size| format!("{taken}/{size}"));
    let rest = [
        ("number", team.leader.into()),
        ("levels", levels(terms, stage).into()),
        ("size", size.into()),
        ("vocations", vocations(terms, stage).into()),
        ("starts", starts.into()),
        ("starts-hint", hint),
        ("leader", team.name.as_str().into()),
        ("leads", leads.into()),
        ("status", status_name(team.status).into()),
        ("can-edit", (!leads && team.status != TeamStatus::Rejected).into()),
    ];
    Value::map(goal.shown().into_iter().chain(rest))
}

fn levels(terms: &TeamTerms, stage: &Stage) -> String {
    match terms.levels {
        (0, 0) => text(stage, "any"),
        (0, most) => format!("< {most}"),
        (least, 0) => format!("> {least}"),
        (least, most) => format!("{least}-{most}"),
    }
}

fn vocations(terms: &TeamTerms, stage: &Stage) -> String {
    let asked = callings(terms.vocations);
    if asked.is_empty() {
        return stage.interface.translate("spell-list.menu.all-vocations", &[]);
    }
    asked.into_iter().map(|name| calling(name, stage)).collect::<Vec<_>>().join(", ")
}

fn calling(name: &str, stage: &Stage) -> String {
    stage.interface.translate(&format!("spell-list.vocations.{name}"), &[])
}

fn assemble(teams: &Teams, own: Option<&str>, game: &Game, stage: &Stage) -> Value {
    let activity = teams.own.as_ref().map(|team| {
        let goal = goals::name(team.terms.goal, game, stage);
        format!("{}: {}", goal.title, goal.name)
    });
    let mut members: Vec<_> = teams.own.iter().flat_map(|team| &team.members).collect();
    members.sort_by_cached_key(|member| (rank(member.status), member.name.to_lowercase()));
    let accepted = teams.accepted();
    // Who leads may say that there are others, who do not use this window.
    let size = teams.own.as_ref().and_then(|team| team.terms.size);
    let free = teams.own.as_ref().and_then(|team| team.terms.places).unwrap_or_default();
    let others = size.map_or(0, |size| size.saturating_sub(free).saturating_sub(accepted));
    let count = |number: u16| Value::from(u32::from(number));
    let some = |number: u16| if number == 0 { Value::Nil } else { count(number) };
    // ASSUMED(15.40): only who was accepted is counted here.
    let of = |name: &str| {
        let is_one =
            |member: &&&TeamMember| member.status == TeamStatus::Accepted && calling_of(member.vocation) == Some(name);
        members.iter().filter(is_one).count().try_into().unwrap_or(u16::MAX)
    };
    Value::map([
        ("is-listed", teams.own.is_some().into()),
        ("activity", activity.map_or(Value::Nil, Value::from)),
        ("day", day(&teams.starts_at, stage)),
        ("counts", Value::map(CALLINGS.map(|name| (name, count(of(name)))))),
        ("others", some(others)),
        ("size", some(size.unwrap_or_default())),
        ("accepted", count(accepted)),
        ("invited", count(teams.count(TeamStatus::Invited))),
        ("pending", count(teams.count(TeamStatus::Pending))),
        ("rejected", count(teams.count(TeamStatus::Rejected))),
        ("is-empty", members.is_empty().into()),
        ("members", Value::List(members.iter().map(|member| member_row(member, own, stage)).collect())),
    ])
}

fn member_row(member: &TeamMember, own: Option<&str>, stage: &Stage) -> Value {
    Value::map([
        ("number", member.character.into()),
        ("name", member.name.as_str().into()),
        ("leads", (own == Some(&*member.name)).into()),
        ("level", u32::from(member.level).into()),
        ("vocation", calling_of(member.vocation).map(|name| calling(name, stage)).unwrap_or_default().into()),
        ("status", status_name(member.status).into()),
    ])
}
