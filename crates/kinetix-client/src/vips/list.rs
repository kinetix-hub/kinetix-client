// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the list shows, and in which order.

use std::cmp::{Ordering, Reverse};

use kinetix_protocol::{Vip, VipState};
use kinetix_state::Vips;
use kinetix_ui::{Interface, Value};
use toml::{Table, Value as Kind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Name,
    Icon,
    State,
}

const ALL: [(By, &str); 3] = [(By::Name, "name"), (By::Icon, "type"), (By::State, "status")];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sorting {
    /// Who is equal by one goes by the next. The last chosen one is the first.
    by: [By; 3],
    pub hides_away: bool,
    pub shows_groups: bool,
}

impl Default for Sorting {
    // ASSUMED(15.40): how the official client sorts them at first.
    fn default() -> Self {
        Self { by: [By::State, By::Name, By::Icon], hides_away: false, shows_groups: false }
    }
}

fn named(name: &str) -> Option<By> {
    ALL.iter().find(|(_, known)| *known == name).map(|(by, _)| *by)
}

fn name_of(by: By) -> &'static str {
    ALL.iter().find(|(known, _)| *known == by).map_or("", |(_, name)| name)
}

fn place(state: VipState) -> u8 {
    match state {
        VipState::Online => 0,
        VipState::Training => 1,
        VipState::Pending => 2,
        VipState::Offline => 3,
    }
}

fn state_name(state: VipState) -> &'static str {
    match state {
        VipState::Online => "online",
        VipState::Training => "training",
        VipState::Pending => "pending",
        VipState::Offline => "offline",
    }
}

impl Sorting {
    /// What the file says may be wrong.
    pub fn read(kept: Option<&Kind>) -> Self {
        let mut sorting = Self::default();
        let Some(kept) = kept else { return sorting };
        let is = |name: &str| kept.get(name).and_then(Kind::as_bool).unwrap_or_default();
        (sorting.hides_away, sorting.shows_groups) = (is("hides-away"), is("shows-groups"));
        let by = kept.get("by").and_then(Kind::as_array).into_iter().flatten().filter_map(Kind::as_str);
        for name in by.take(ALL.len()).collect::<Vec<_>>().into_iter().rev() {
            sorting.sort_by(name);
        }
        sorting
    }

    pub fn kept(self) -> Kind {
        let by = self.by.map(|by| Kind::from(name_of(by)));
        let parts = [
            ("by", Kind::Array(by.to_vec())),
            ("hides-away", self.hides_away.into()),
            ("shows-groups", self.shows_groups.into()),
        ];
        Kind::Table(Table::from_iter(parts.map(|(name, kind)| (name.to_owned(), kind))))
    }

    pub fn value(self) -> Value {
        Value::map([("hides-away", self.hides_away.into()), ("shows-groups", self.shows_groups.into())])
    }

    pub fn sort_by(&mut self, name: &str) {
        let Some(new) = named(name) else { return };
        // It is a stable sort: the others stay as they were.
        self.by.sort_by_key(|by| *by != new);
    }

    fn compare(self, one: &Vip, other: &Vip) -> Ordering {
        let by = |by| match by {
            By::Name => one.name.to_lowercase().cmp(&other.name.to_lowercase()),
            By::Icon => Reverse(one.icon).cmp(&Reverse(other.icon)),
            By::State => place(one.state).cmp(&place(other.state)),
        };
        let [first, second, third] = self.by.map(by);
        first.then(second).then(third)
    }
}

/// The groups by name, without the ones where nobody is, and in the end who is in none. Without groups, one with everyone.
pub fn shown(vips: &Vips, sorting: Sorting, is_lit: impl Fn(u32) -> bool, interface: &Interface) -> Value {
    let mut seen: Vec<_> = vips.iter().filter(|vip| !(sorting.hides_away && vip.state == VipState::Offline)).collect();
    seen.sort_by(|one, other| sorting.compare(one, other));
    let row = |vip: &&&Vip| {
        let state = state_name(vip.state);
        let status = interface.translate(&format!("vips.{state}"), &[]);
        let hint = interface.translate("vips.hint", &[("name", vip.name.as_str().into()), ("status", status.into())]);
        Value::map([
            ("number", vip.number.into()),
            ("name", vip.name.as_str().into()),
            ("icon", vip.icon.into()),
            ("state", if is_lit(vip.number) { "lit" } else { state }.into()),
            ("is-online", (vip.state == VipState::Online).into()),
            ("hint", hint.into()),
        ])
    };
    let part = |title: Value, own: Value, rows: Vec<Value>| {
        Value::map([("title", title), ("own", own), ("rows", Value::List(rows))])
    };
    let parts = if sorting.shows_groups {
        let mut groups: Vec<_> = vips.groups().iter().collect();
        groups.sort_by_key(|group| group.name.to_lowercase());
        let parts = groups.into_iter().map(|group| {
            let rows = seen.iter().filter(|vip| vip.groups.contains(&group.number)).map(|vip| row(&vip)).collect();
            let own = if group.is_own { u32::from(group.number).into() } else { Value::Nil };
            (Value::from(group.name.as_str()), own, rows)
        });
        let rest = seen.iter().filter(|vip| vip.groups.is_empty()).map(|vip| row(&vip)).collect();
        let rest = (interface.translate("vips.no-group", &[]).into(), Value::Nil, rest);
        let parts = parts.chain([rest]).filter(|(.., rows): &(Value, Value, Vec<Value>)| !rows.is_empty());
        parts.map(|(title, own, rows)| part(title, own, rows)).collect()
    } else {
        vec![part(Value::Nil, Value::Nil, seen.iter().map(|vip| row(&vip)).collect())]
    };
    Value::map([("parts", Value::List(parts))])
}
