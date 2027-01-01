// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The lists of the creatures on the screen. The first one is there from the start; premium accounts open others, each
//! with its own filters and order, and the one of the party, with who is far away too.

mod list;
mod row;

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use kinetix_core::Position;
use kinetix_protocol::Kind;
use kinetix_script::MODES;
use kinetix_state::{Creature, State};
use kinetix_ui::{Value, copy_of};
use toml::{Table, Value as Toml};

use crate::fight::Fight;
use crate::layouts::Layouts;
use crate::overhead::is_seen;
use crate::stage::Stage;
use list::{FILTERS, List, compare};
use row::Row;
pub use row::look as look_of;

const WINDOW: &str = "battle";
const DATA: &str = "battle";
const PART: &str = "battle";
const CHOICES: &str = "layout.battle";
const EXPERT: &str = "layout.fight.expert";
/// Lists at the same time, as in the official client, with the one of the party.
const MOST_LISTS: u8 = 20;
/// The number of the list of the party.
const PARTY: u8 = 254;
const NEEDS_PREMIUM: &str = "You need to have Premium Time to use this feature.";
const TOO_MANY: &str = "You cannot open more battle lists.";
const TOO_MANY_FOR_PARTY: &str =
    "You cannot open the party list if there are too many battle lists open. Close a battle list first.";
/// Tiles to each side of the player that are on the screen.
const SEEN: (i32, i32) = (7, 5);
/// Title and lower border of the panel, the buttons of the filters, and the smallest bar to scroll.
const FRAME: u32 = 19;
const BUTTONS: u32 = 48;
const LEAST_ROWS: u32 = 38;

/// Someone in the list, from who is attacked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    First,
    Next,
    Previous,
}

struct Shown {
    list: List,
    is_primary: bool,
    has_premium: bool,
    rows: Vec<Row>,
}

#[derive(Default)]
pub struct Battle {
    is_ready: bool,
    primary: u8,
    lists: BTreeMap<u8, List>,
    /// What each window that is open has now. Without rows until the first time.
    shown: BTreeMap<u8, Option<Shown>>,
    /// In which order the creatures came.
    came: HashMap<u32, u64>,
    count: u64,
    fight: Value,
    language: String,
    next: Option<Instant>,
}

/// Who is at this part of the data.
pub fn creature_of(path: &str, stage: &Stage) -> Option<u32> {
    let path = path.strip_suffix(".look").unwrap_or(path);
    let (_, row) = path.strip_prefix(DATA)?.strip_prefix('.')?.split_once(".creatures.")?;
    row.parse::<usize>().ok()?;
    stage.number(&format!("{path}.number")).map(|number| number as u32)
}

fn away(creature: &Creature, own: Position) -> (i32, i32) {
    let apart = |one: u16, other: u16| (i32::from(one) - i32::from(other)).abs();
    creature.at.map_or((i32::MAX, i32::MAX), |at| (apart(at.x, own.x), apart(at.y, own.y)))
}

/// Whether it is among the tiles that the player sees, on the same floor.
fn is_on_screen(creature: &Creature, own: Position) -> bool {
    let (x, y) = away(creature, own);
    x <= SEEN.0 && y <= SEEN.1 && creature.at.is_some_and(|at| at.z == own.z)
}

/// Tiles from the player, by the longest side.
// ASSUMED(15.40): the official client may count the steps.
fn distance(creature: &Creature, own: Position) -> i32 {
    let (x, y) = away(creature, own);
    x.max(y)
}

impl Battle {
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        // Their panels were closed with the others.
        self.shown.clear();
        stage.change(CHOICES, layouts.read(PART).map_or(Value::Nil, Value::from));
        (self.primary, self.lists) = choices(stage);
        if !self.lists.contains_key(&self.primary) {
            self.lists.insert(self.primary, List::default());
        }
        self.write(stage);
        stage.change(EXPERT, Value::Bool(false));
        self.is_ready = true;
    }

    pub fn close(&mut self, stage: &mut Stage) {
        for list in self.shown.keys() {
            stage.close(&copy_of(WINDOW, list));
        }
        stage.change(DATA, Value::Nil);
        stage.change("fight", Value::Nil);
        *self = Self::default();
    }

    /// The window of the first list.
    pub fn window(&self) -> String {
        copy_of(WINDOW, self.primary)
    }

    pub fn party_window() -> String {
        copy_of(WINDOW, PARTY)
    }

    /// Opens the first list, or closes it.
    pub fn toggle(&self, stage: &mut Stage) {
        let name = self.window();
        if stage.interface.is_open(&name) {
            stage.close(&name);
        } else {
            stage.change(&format!("{CHOICES}.lists.{}.open", self.primary), Value::Bool(true));
        }
    }

    /// The same with the list of the party, which only premium accounts open.
    pub fn toggle_party(&self, stage: &mut Stage) {
        let name = Self::party_window();
        if stage.interface.is_open(&name) {
            stage.close(&name);
        } else {
            stage.change(&format!("{CHOICES}.party"), Value::Bool(true));
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.next
    }

    /// `time` is the one of the fight. Returns why something that was asked for was not done.
    pub fn update(
        &mut self,
        state: &State,
        fight: &Fight,
        time: u64,
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> Option<&'static str> {
        if !self.is_ready {
            return None;
        }
        self.tell_fight(state, fight, stage);
        let refusal = self.follow_choices(state, stage, layouts);
        let is_new = self.language != stage.interface.language();
        stage.interface.language().clone_into(&mut self.language);
        let around = self.around(state);
        let own = state.map().center().unwrap_or_default();
        for (id, shown) in &mut self.shown {
            let Some(list) = self.lists.get(id) else { continue };
            let is_party = *id == PARTY;
            let is_there = |creature: &Creature| match is_party {
                true => creature.is_in_party() || is_of_member(state, creature),
                false => is_on_screen(creature, own) && is_seen(creature),
            };
            let rows = ordered(list, &around, own, is_there).into_iter().map(|(id, _, creature)| {
                Row::new(*id, creature, state, fight, time, !is_on_screen(creature, own)).in_party(creature, is_party)
            });
            let has_premium = state.standing().has_premium;
            let is_primary = *id == self.primary;
            let new = Shown { list: list.clone(), is_primary, has_premium, rows: rows.collect() };
            show(*id, shown.as_ref().filter(|_| !is_new), &new, stage);
            *shown = Some(new);
        }
        self.next = fight.next_change(time).map(|left| Instant::now() + Duration::from_millis(left.into()));
        refusal
    }

    /// Who is attacked next, in the order of the first list, also while its window is closed. It goes around, and `None`
    /// is for nobody else.
    // ASSUMED(15.40): the official client decides it out of the QML. The ones that the list hides, the NPCs, the own
    // summons and who is out of the screen are not attacked.
    pub fn beside(&mut self, other: Other, state: &State, fight: &Fight) -> Option<u32> {
        let own = state.map().center()?;
        let player = state.greeting().map(|greeting| greeting.player);
        let around = self.around(state);
        let list = self.lists.get(&self.primary)?;
        let can_be = |creature: &Creature| {
            let is_own = matches!(creature.kind, Kind::Servant(master) if Some(master) == player);
            is_on_screen(creature, own) && is_seen(creature) && creature.kind != Kind::Npc && !is_own
        };
        let all: Vec<_> = ordered(list, &around, own, can_be).into_iter().map(|(id, ..)| *id).collect();
        let now = fight.attacked().and_then(|attacked| all.iter().position(|id| *id == attacked));
        let next = match (other, now) {
            (Other::First, _) | (Other::Next, None) => 0,
            (Other::Next, Some(now)) => (now + 1) % all.len(),
            (Other::Previous, now) => now.filter(|now| *now > 0).unwrap_or(all.len()).checked_sub(1)?,
        };
        all.get(next).copied().filter(|id| fight.attacked() != Some(*id))
    }

    /// Everyone on the floor of the player or in the party, and when each one came.
    // The official client does not list the player, not even in the party.
    fn around<'a>(&mut self, state: &'a State) -> Vec<(u32, u64, &'a Creature)> {
        let own = state.greeting().map(|greeting| greeting.player);
        let floor = state.map().center().map(|center| center.z);
        let is_there = |id: u32, creature: &Creature| {
            let is_near = creature.at.is_some_and(|at| Some(at.z) == floor) && is_seen(creature);
            Some(id) != own && (is_near || creature.is_in_party() || is_of_member(state, creature))
        };
        let mut there: Vec<_> = state.creatures().iter().filter(|(id, creature)| is_there(*id, creature)).collect();
        there.sort_by_key(|(id, _)| *id);
        self.came.retain(|id, _| there.binary_search_by_key(id, |(id, _)| *id).is_ok());
        let when = |id: u32| {
            *self.came.entry(id).or_insert_with(|| {
                self.count += 1;
                self.count
            })
        };
        let mut when = when;
        there.into_iter().map(|(id, creature)| (id, when(id), creature)).collect()
    }

    /// The windows change what is chosen, and the player closes them.
    fn follow_choices(&mut self, state: &State, stage: &mut Stage, layouts: &Layouts) -> Option<&'static str> {
        let (primary, mut lists) = choices(stage);
        let mut refusal = None;
        let has_premium = state.standing().has_premium;
        let asks_party = stage.is_true(&format!("{CHOICES}.party"));
        if asks_party {
            let open = lists.iter().filter(|(id, list)| **id != PARTY && list.is_open).count();
            match open < usize::from(MOST_LISTS) {
                _ if !has_premium => refusal = Some(NEEDS_PREMIUM),
                true => lists.entry(PARTY).or_default().is_open = true,
                false => refusal = Some(TOO_MANY_FOR_PARTY),
            }
        }
        if stage.is_true(&format!("{CHOICES}.more")) {
            let open = lists.values().filter(|list| list.is_open).count();
            let has_room = open < usize::from(MOST_LISTS);
            let free = (0..MOST_LISTS).find(|free| has_room && !lists.contains_key(free));
            match free {
                _ if !has_premium => refusal = Some(NEEDS_PREMIUM),
                Some(free) => drop(lists.insert(free, List::default())),
                None => refusal = Some(TOO_MANY),
            }
        }
        let closed: Vec<_> =
            self.shown.keys().copied().filter(|id| !stage.interface.is_open(&copy_of(WINDOW, id))).collect();
        for id in closed {
            self.shown.remove(&id);
            stage.change(&format!("{DATA}.{id}"), Value::Nil);
            // What was chosen for the others is lost with them.
            match lists.get_mut(&id) {
                Some(list) if id == primary || id == PARTY => list.is_open = false,
                _ => drop(lists.remove(&id)),
            }
        }
        let is_known = lists.contains_key(&primary);
        if (primary, &lists) != (self.primary, &self.lists) && is_known {
            (self.primary, self.lists) = (primary, lists);
            layouts.keep(PART, Some(self.kept()));
            self.write(stage);
        } else if refusal.is_some() || asks_party || !is_known {
            self.write(stage);
        }
        // The one of the party waits for the server to tell whether the account is premium.
        let is_new =
            |(id, list): &(&u8, &List)| list.is_open && !self.shown.contains_key(id) && (**id != PARTY || has_premium);
        let new: Vec<_> = self.lists.iter().filter(is_new).map(|(id, _)| *id).collect();
        for id in new {
            // What the window needs to know its size.
            let list = self.lists.get(&id).cloned().unwrap_or_default();
            let new = Shown { list, is_primary: id == self.primary, has_premium, rows: Vec::new() };
            show(id, None, &new, stage);
            stage.open_window(&copy_of(WINDOW, id));
            self.shown.insert(id, None);
        }
        refusal
    }

    fn kept(&self) -> Toml {
        let lists = self.lists.iter().map(|(id, list)| (id.to_string(), Toml::Table(list.kept())));
        let parts = [("primary", Toml::from(i64::from(self.primary))), ("lists", Toml::Table(lists.collect()))];
        Toml::Table(parts.into_iter().map(|(name, value)| (name.to_owned(), value)).collect::<Table>())
    }

    fn write(&self, stage: &mut Stage) {
        stage.change(CHOICES, self.kept().into());
    }

    /// How the character fights, for the buttons beside what it wears.
    fn tell_fight(&mut self, state: &State, fight: &Fight, stage: &mut Stage) {
        let tactics = fight.tactics();
        let number = |creature: Option<u32>| creature.map_or(Value::Nil, Value::from);
        let has_expert = state.greeting().is_some_and(|greeting| greeting.has_expert_mode);
        let value = Value::map([
            ("attacked", number(fight.attacked())),
            ("followed", number(fight.followed())),
            ("chases", tactics.chases.into()),
            ("secure", tactics.is_secure.into()),
            ("mode", MODES.get(usize::from(tactics.pvp)).copied().unwrap_or_default().into()),
            ("has-expert", has_expert.into()),
        ]);
        if self.fight != value {
            stage.change("fight", value.clone());
            self.fight = value;
        }
    }
}

/// Whether it serves someone of the party of the player.
// ASSUMED(15.40): the official client goes by the mark of the summon, which our server does not send.
fn is_of_member(state: &State, creature: &Creature) -> bool {
    let Kind::Servant(master) = creature.kind else { return false };
    state.creatures().get(master).is_some_and(Creature::is_in_party)
}

/// The ones that a list has and does not hide, in its order.
fn ordered<'a, 'b>(
    list: &List,
    around: &'a [(u32, u64, &'b Creature)],
    own: Position,
    is_there: impl Fn(&Creature) -> bool,
) -> Vec<&'a (u32, u64, &'b Creature)> {
    let mut creatures: Vec<_> =
        around.iter().filter(|(.., creature)| is_there(creature) && !list.hides(creature)).collect();
    creatures.sort_by(|(_, came, one), (_, after, other)| {
        let by = |sort| compare(sort, (*came, one), (*after, other), own);
        by(list.sort).then_with(|| by(list.before)).then(came.cmp(after))
    });
    creatures
}

/// What the windows have for each list. It is read as something that anyone could write.
fn choices(stage: &Stage) -> (u8, BTreeMap<u8, List>) {
    let value = stage.value(CHOICES);
    let Value::Map(parts) = &value else { return Default::default() };
    let known = |id: &str| id.parse().ok().filter(|&id| id < MOST_LISTS || id == PARTY);
    let mut lists: BTreeMap<_, _> = match parts.get("lists") {
        Some(Value::Map(lists)) => lists.iter().filter_map(|(id, list)| Some((known(id)?, List::read(list)))).collect(),
        _ => BTreeMap::new(),
    };
    let primary = parts.get("primary").and_then(Value::number).filter(|&id| (0.0..MOST_LISTS.into()).contains(&id));
    let primary = primary.unwrap_or(0.0) as u8;
    // Only the first one and the one of the party are remembered while they are closed.
    lists.retain(|id, list| list.is_open || *id == primary || *id == PARTY);
    (primary, lists)
}

fn show(id: u8, before: Option<&Shown>, new: &Shown, stage: &mut Stage) {
    let path = |part: &str| format!("{DATA}.{id}.{part}");
    let is_same = before.is_some_and(|before| {
        (&before.list, before.is_primary, before.has_premium) == (&new.list, new.is_primary, new.has_premium)
    });
    if !is_same {
        let (list, is_party) = (&new.list, id == PARTY);
        let title = match list.name.is_empty() {
            true => stage.interface.translate(if is_party { "battle.party-title" } else { "battle.title" }, &[]),
            false => list.name.clone(),
        };
        let note = match new.has_premium {
            true => String::new(),
            false => stage.interface.translate("battle.menu.premium", &[]),
        };
        let another = stage.interface.translate("battle.open-another", &[]);
        let least = FRAME + LEAST_ROWS + if list.has_filters { BUTTONS } else { 0 };
        let filter = |name: &&str| {
            let is_hidden = list.hidden.contains(name);
            let what = stage.interface.translate(&format!("battle.{name}"), &[]);
            let hint = if is_hidden { "battle.show" } else { "battle.hide" };
            let hint = stage.interface.translate(hint, &[("what", what.into())]);
            Value::map([
                ("list", u32::from(id).into()),
                ("name", (*name).into()),
                ("shown", (!is_hidden).into()),
                ("hint", hint.into()),
            ])
        };
        // Everyone in the party is of the first row.
        let rows = FILTERS.iter().take(if is_party { 1 } else { FILTERS.len() });
        let rows = rows.map(|row| Value::List(row.iter().map(filter).collect())).collect();
        let parts = [
            ("number", u32::from(id).into()),
            ("title", title.into()),
            ("primary", new.is_primary.into()),
            ("has-filters", list.has_filters.into()),
            ("party", is_party.into()),
            ("premium", new.has_premium.into()),
            ("another-hint", format!("{another} {note}").trim_end().into()),
            ("note", note.into()),
            ("others", (!is_party).into()),
            ("filters", Value::List(rows)),
            ("least-height", least.into()),
        ];
        parts.into_iter().for_each(|(part, value)| stage.change(&path(part), value));
    }
    let rows = before.map(|before| &before.rows);
    if rows.is_none_or(|rows| rows.len() != new.rows.len()) {
        stage.change(&path("creatures"), Value::List(new.rows.iter().map(Row::value).collect()));
        return;
    }
    for (index, (before, row)) in rows.into_iter().flatten().zip(&new.rows).enumerate() {
        if before != row {
            stage.change(&path(&format!("creatures.{index}")), row.value());
        }
    }
}

#[cfg(test)]
mod tests;
