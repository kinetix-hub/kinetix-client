// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What each page of the Social window shows, and which boxes of them were marked.

use kinetix_protocol::{AccountCharacter, AccountFacts, Badge, Blocked, Friend, Invitation, Openness};
use kinetix_ui::Value;

use super::{CHOICE, DATA, INVITATIONS, MARKS, SEARCH, Search, Social, TABS};
use crate::clock::moment;
use crate::inspect::look;
use crate::stage::Stage;

/// Looking for others to hunt with. ASSUMED(15.40): nothing tells of them yet, so they are seen and do not open.
const TEAMS: [&str; 2] = ["join", "assemble"];
/// How the groups of friends are numbered. The first is of who is not a friend.
const GROUPS: [&str; 4] = ["others", "contacts", "friends", "close"];
/// What the player chose to see of the lists.
const FILTERS: [&str; 3] = ["group", "list", "badges"];

fn group_name(group: u8) -> &'static str {
    GROUPS.get(usize::from(group)).copied().unwrap_or("others")
}

/// Nothing when there is no text.
fn told(text: &str) -> Value {
    if text.is_empty() { Value::Nil } else { text.into() }
}

fn at(time: u32) -> Value {
    moment(time.into()).into()
}

/// The choices of the lists together, to know when one of them changes.
pub fn filters(stage: &Stage) -> String {
    FILTERS.map(|name| stage.text(&format!("{CHOICE}.{name}"))).join(" ")
}

/// What everyone may see, who is a friend may see too.
pub fn everyone(rules: &[Openness]) -> Openness {
    rules.iter().find(|rule| rule.group == 0).copied().unwrap_or_default()
}

pub fn with(rule: Openness, everyone: Openness) -> Openness {
    Openness {
        group: rule.group,
        characters: rule.characters || everyone.characters,
        account: rule.account || everyone.account,
        inspection: rule.inspection || everyone.inspection,
    }
}

fn marked(stage: &Stage, list: &str) -> Vec<Value> {
    match stage.value(&format!("{MARKS}.{list}")) {
        Value::List(rows) => rows,
        _ => Vec::new(),
    }
}

fn is_marked(row: &Value, name: &str) -> bool {
    matches!(row.get(name), Some(Value::Bool(true)))
}

pub fn marked_badges(stage: &Stage) -> Vec<(u32, bool)> {
    let rows = marked(stage, "badges");
    let badge = |row: &Value| Some((row.get("number")?.number()? as u32, is_marked(row, "is-shown")));
    rows.iter().filter_map(badge).collect()
}

pub fn marked_rules(stage: &Stage) -> Vec<Openness> {
    let rule = |row: &Value| {
        Some(Openness {
            group: row.get("group")?.number()? as u8,
            characters: is_marked(row, "characters"),
            account: is_marked(row, "account"),
            inspection: is_marked(row, "inspection"),
        })
    };
    marked(stage, "rules").iter().filter_map(rule).collect()
}

pub fn show(social: &Social, stage: &mut Stage) {
    let chosen = |name: &str| stage.text(&format!("{CHOICE}.{name}"));
    let (group, badges) = (chosen("group"), chosen("badges"));
    let friends = social.friends.iter().filter(|friend| group == "all" || group_name(friend.group) == group);
    let of = |is_received| social.invitations.iter().filter(move |invitation| invitation.is_received == is_received);
    let counts = [of(true).count(), of(false).count(), social.blocked.len()].map(|count| Value::Number(count as f64));
    let shown = Value::map([
        ("tabs", tabs(social, stage)),
        ("friends", Value::List(friends.map(friend).collect())),
        ("received", Value::List(of(true).map(invitation).collect())),
        ("sent", Value::List(of(false).map(invitation).collect())),
        ("blocked", Value::List(social.blocked.iter().map(blocked).collect())),
        ("counts", Value::map(["received", "sent", "blocked"].into_iter().zip(counts))),
        ("search", search(&social.search)),
        ("searches", (social.tab == SEARCH && social.visited.is_none()).into()),
        ("visits", social.visited.is_some().into()),
        ("can-search", stage.value(&format!("{DATA}.can-search"))),
    ]);
    stage.change(DATA, shown);
    let badges = social.badges.iter().filter(|badge| match badges.as_str() {
        "locked" => !badge.is_own,
        "unlocked" => badge.is_own,
        "displayed" => badge.is_shown,
        "hidden" => !badge.is_shown,
        _ => true,
    });
    let everyone = everyone(&social.rules);
    let marks = Value::map([
        ("badges", Value::List(badges.map(badge).collect())),
        ("rules", Value::List(social.rules.iter().map(|rule| openness(*rule, everyone)).collect())),
    ]);
    stage.change(MARKS, marks);
}

fn tabs(social: &Social, stage: &Stage) -> Value {
    let why = stage.interface.translate("social.no-teams", &[]);
    let team = |name: &str| Value::map([("name", name.into()), ("why", why.as_str().into())]);
    let has_invitation = social.invitations.iter().any(|invitation| invitation.is_received);
    let page = |name: &str| {
        let calls = name == INVITATIONS && has_invitation;
        Value::map([("name", name.into()), ("calls", calls.into())])
    };
    Value::List(TEAMS.map(team).into_iter().chain(TABS.map(page)).collect())
}

fn friend(friend: &Friend) -> Value {
    Value::map([
        ("account", friend.account.into()),
        ("name", friend.name.as_str().into()),
        ("title", told(&friend.title)),
        ("vocation", friend.vocation.as_str().into()),
        ("world", friend.world.as_str().into()),
        ("level", u32::from(friend.level).into()),
        ("look", look(&friend.outfit)),
        ("group", group_name(friend.group).into()),
    ])
}

fn invitation(invitation: &Invitation) -> Value {
    Value::map([
        ("account", invitation.account.into()),
        ("name", invitation.name.as_str().into()),
        ("title", told(&invitation.title)),
        ("by", invitation.by.as_str().into()),
        ("at", at(invitation.at)),
    ])
}

fn blocked(blocked: &Blocked) -> Value {
    let account = ("account", blocked.account.into());
    Value::map([account, ("name", blocked.name.as_str().into()), ("at", at(blocked.at))])
}

fn search(search: &Search) -> Value {
    let step = match search {
        Search::Nothing => "nothing",
        Search::Waiting => "waiting",
        Search::NobodyFound => "nobody",
        Search::Found { .. } => "found",
    };
    let mut shown = vec![("step", step.into())];
    if let Search::Found { account, is_done } = search {
        let has_main = account.characters.iter().any(|character| character.is_main);
        let can_ask = has_main && !account.is_known && !account.is_blocked && !is_done;
        shown.extend([
            ("facts", account.facts.as_ref().map(facts).unwrap_or_default()),
            ("characters", Value::List(account.characters.iter().map(character).collect())),
            ("can-ask", can_ask.into()),
        ]);
    }
    Value::map(shown)
}

fn facts(facts: &AccountFacts) -> Value {
    let badge = |(number, name): &(u32, String)| {
        Value::map([("picture", format!("n{number}").into()), ("name", name.as_str().into())])
    };
    Value::map([
        ("is-online", facts.is_online.into()),
        ("last-login", at(facts.last_login)),
        ("has-premium", facts.has_premium.into()),
        ("loyalty", told(&facts.loyalty)),
        ("badges", Value::List(facts.badges.iter().map(badge).collect())),
    ])
}

fn character(character: &AccountCharacter) -> Value {
    Value::map([
        ("number", character.number.into()),
        ("name", character.name.as_str().into()),
        ("title", told(&character.title)),
        ("vocation", character.vocation.as_str().into()),
        ("world", character.world.as_str().into()),
        ("level", u32::from(character.level).into()),
        ("look", look(&character.outfit)),
        ("is-main", character.is_main.into()),
        ("is-online", character.is_online.into()),
    ])
}

fn badge(badge: &Badge) -> Value {
    Value::map([
        ("number", badge.number.into()),
        ("picture", format!("n{}", badge.number).into()),
        ("name", badge.name.as_str().into()),
        ("about", badge.about.as_str().into()),
        ("is-own", badge.is_own.into()),
        ("is-shown", badge.is_shown.into()),
    ])
}

/// Of a friend, what everyone may see cannot be taken away.
fn openness(rule: Openness, everyone: Openness) -> Value {
    let shown = with(rule, everyone);
    let is_friend = rule.group != 0;
    Value::map([
        ("group", u32::from(rule.group).into()),
        ("name", group_name(rule.group).into()),
        ("characters", shown.characters.into()),
        ("account", shown.account.into()),
        ("inspection", shown.inspection.into()),
        ("characters-held", (is_friend && everyone.characters).into()),
        ("account-held", (is_friend && everyone.account).into()),
        ("inspection-held", (is_friend && everyone.inspection).into()),
    ])
}
