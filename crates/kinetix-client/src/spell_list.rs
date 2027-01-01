// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window that lists the spells of the game: which ones are seen, and all about the one that is chosen.

pub mod filter;

use std::path::Path;
use std::rc::Rc;

use kinetix_assets::{Spell, SpellGroup, Spells, Vocation};
use kinetix_protocol::{Message, SpellPart};
use kinetix_state::State;
use kinetix_ui::{Interface, Value};
use toml::Value as Kind;

use crate::action_bars::{GROUPS, can_cast};
use crate::layouts::Layouts;
use crate::stage::Stage;
use filter::{FILTERS, Filter};

pub const WINDOW: &str = "spell-list";
const DATA: &str = "spell-list";
const TURNED: &str = "layout.spell-list.turned";
const PART: &str = "spell-list";
/// By the number that the server gives them; the one of a promotion is ten more.
pub const VOCATIONS: [(Vocation, &str); 5] = [
    (Vocation::Knight, "knight"),
    (Vocation::Paladin, "paladin"),
    (Vocation::Sorcerer, "sorcerer"),
    (Vocation::Druid, "druid"),
    (Vocation::Monk, "monk"),
];

/// All the spells. Without the file, there are none.
pub fn open_spells(root: &Path) -> Rc<Spells> {
    let spells = Spells::open(&root.join("assets/spells.json"));
    Rc::new(spells.inspect_err(|error| eprintln!("the spells are not known: {error}")).unwrap_or_default())
}

/// The one of the character, whether it was promoted or not. Who just began may have none.
pub fn vocation_of(state: &State) -> Option<Vocation> {
    let own = usize::from(state.standing().vocation % 10).checked_sub(1)?;
    VOCATIONS.get(own).map(|(own, _)| *own)
}

/// Whether what the lists say of the spells may be another after this.
pub fn changes_spells(message: &Message) -> bool {
    matches!(message, Message::Spells(_) | Message::SpellChanges(_) | Message::Player(_) | Message::Standing(_))
}

/// The spell whose picture is at this part of the data.
pub fn spell_at(path: &str, stage: &Stage) -> Option<u16> {
    path.strip_prefix(DATA)?.strip_prefix(".rows.")?;
    stage.number(&format!("{path}.number")).map(|number| number as u16)
}

/// What decides which spells are seen, besides the game.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Given {
    filter: Filter,
    language: String,
}

#[derive(Default)]
pub struct SpellList {
    spells: Rc<Spells>,
    turned: Vec<&'static str>,
    given: Option<Given>,
    /// The ones that are seen, and whether each one cannot be cast.
    rows: Vec<(u16, bool)>,
    chosen: Option<u16>,
    /// Something of the character is another.
    is_stale: bool,
}

impl SpellList {
    pub fn new(spells: Rc<Spells>) -> Self {
        Self { spells, ..Self::default() }
    }

    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let read = layouts.read(PART);
        let names = read.as_ref().and_then(Kind::as_array).into_iter().flatten().filter_map(Kind::as_str);
        let names: Vec<_> = names.collect();
        self.turned = FILTERS.into_iter().filter(|name| names.contains(name)).collect();
        let turned = self.turned.iter().map(|name| ((*name).to_owned(), Value::Bool(true)));
        stage.change(TURNED, Value::Map(turned.collect()));
        self.forget(stage);
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        self.forget(stage);
        *self = Self { spells: std::mem::take(&mut self.spells), ..Self::default() };
    }

    fn forget(&mut self, stage: &mut Stage) {
        stage.change(DATA, Value::Nil);
        (self.given, self.chosen) = (None, None);
        self.rows.clear();
    }

    pub fn hear(&mut self, message: &Message) {
        self.is_stale |= changes_spells(message);
    }

    /// Shows what changed, and remembers what the player wants to see.
    pub fn update(&mut self, state: &State, stage: &mut Stage, layouts: &Layouts) {
        let is_turned = |name: &&str| stage.is_true(&format!("{TURNED}.{name}"));
        let turned: Vec<_> = FILTERS.into_iter().filter(is_turned).collect();
        if turned != self.turned {
            layouts.keep(PART, Some(Kind::Array(turned.iter().map(|name| (*name).into()).collect())));
            self.turned.clone_from(&turned);
        }
        if !stage.interface.is_open(WINDOW) {
            if self.given.is_some() {
                self.forget(stage);
            }
            return;
        }
        let given = Given {
            filter: Filter { search: stage.text(&format!("{DATA}.search")).to_lowercase(), turned },
            language: stage.interface.language().to_owned(),
        };
        let is_new = self.is_stale || self.given.as_ref() != Some(&given);
        if is_new {
            self.show_rows(&given, state, stage);
        }
        let chosen = stage.number(&format!("{DATA}.chosen")).map(|number| number as u16);
        let chosen = chosen.filter(|chosen| self.rows.iter().any(|(spell, _)| spell == chosen));
        let chosen = chosen.or_else(|| self.rows.first().map(|(spell, _)| *spell));
        if is_new || chosen != self.chosen {
            let spell = chosen.and_then(|chosen| self.spells.get(chosen));
            let about = spell.map_or(Value::Nil, |spell| about(spell, state, &stage.interface));
            stage.change(&format!("{DATA}.chosen"), chosen.map_or(Value::Nil, |chosen| u32::from(chosen).into()));
            stage.change(&format!("{DATA}.about"), about);
            self.chosen = chosen;
        }
        (self.given, self.is_stale) = (Some(given), false);
    }

    fn show_rows(&mut self, given: &Given, state: &State, stage: &mut Stage) {
        let is_seen = |spell: &&Spell| given.filter.sees(spell, state);
        let seen: Vec<_> = self.spells.iter().filter(is_seen).collect();
        let rows: Vec<_> = seen.iter().map(|spell| (spell.id, !can_cast(spell, state))).collect();
        let is_same = rows.len() == self.rows.len() && rows.iter().zip(&self.rows).all(|(new, old)| new.0 == old.0);
        if is_same && !rows.is_empty() {
            for (place, ((_, is_dim), _)) in
                rows.iter().zip(&self.rows).enumerate().filter(|(_, (new, old))| new != old)
            {
                stage.change(&format!("{DATA}.rows.{place}.dim"), (*is_dim).into());
            }
        } else {
            let row = |(spell, (_, is_dim)): (&&Spell, &(u16, bool))| {
                Value::map([
                    ("number", u32::from(spell.id).into()),
                    ("name", spell.name.as_str().into()),
                    ("words", spell.words.as_str().into()),
                    ("icon", spell.icon.map_or(Value::Nil, |icon| u32::from(icon).into())),
                    ("dim", (*is_dim).into()),
                ])
            };
            stage.change(&format!("{DATA}.rows"), Value::List(seen.iter().zip(&rows).map(row).collect()));
        }
        self.rows = rows;
    }
}

/// As the official client writes it, which never uses hours.
pub fn time(milliseconds: i64) -> String {
    let milliseconds = milliseconds.max(0);
    let (minutes, rest) = (milliseconds / 60_000, milliseconds % 60_000);
    let seconds = rest as f64 / 1000.0;
    match (minutes, rest) {
        (0, _) => format!("{seconds}s"),
        (_, 0) => format!("{minutes}min"),
        _ => format!("{minutes}min {seconds}s"),
    }
}

/// What it costs to this character.
pub fn mana(spell: &Spell, state: &State) -> i64 {
    (i64::from(spell.mana) + state.change_of(spell.id, SpellPart::Mana)).max(0)
}

/// What its magic is made of.
pub fn magic(spell: &Spell, interface: &Interface) -> String {
    match spell.element {
        Some(element) => interface.translate(&format!("elements.{element}"), &[]),
        None if spell.is_of_weapon => interface.translate("spell-list.variable", &[]),
        None => "-".to_owned(),
    }
}

pub fn group_name(group: SpellGroup, interface: &Interface) -> Option<String> {
    let (_, name) = GROUPS.iter().find(|(known, _)| *known == group)?;
    Some(interface.translate(&format!("actions.groups.{name}"), &[]))
}

/// The names of its groups, and how long this character waits for the other spells of each one.
pub fn groups(spell: &Spell, state: &State, interface: &Interface) -> (Vec<String>, Vec<String>) {
    let (first, second) = spell.group_waits;
    let groups = [(spell.group, first, SpellPart::GroupWait), (spell.second_group, second, SpellPart::SecondGroupWait)];
    let told = |(group, wait, part)| {
        let wait = i64::from(wait) * 1000 + state.change_of(spell.id, part);
        Some((group_name(group, interface)?, time(wait)))
    };
    groups.into_iter().filter_map(told).unzip()
}

/// What the window says of a spell, with what is different for this character.
fn about(spell: &Spell, state: &State, interface: &Interface) -> Value {
    let tr = |key: &str| interface.translate(key, &[]);
    let vocations = VOCATIONS.iter().filter(|(vocation, _)| spell.vocations.contains(vocation));
    let vocations: Vec<_> = vocations.map(|(_, name)| tr(&format!("spell-list.vocations.{name}"))).collect();
    let wait = time(i64::from(spell.wait) * 1000 + state.change_of(spell.id, SpellPart::Wait));
    let (groups, group_waits) = groups(spell, state, interface);
    let waits: Vec<_> = std::iter::once(wait).chain(group_waits).collect();
    let magic = magic(spell, interface);
    let mana = mana(spell, state);
    Value::map([
        ("name", spell.name.as_str().into()),
        ("words", spell.words.as_str().into()),
        ("vocation", vocations.join(", ").into()),
        ("group", groups.join(" / ").into()),
        ("type", tr(if spell.rune.is_some() { "spell-list.rune" } else { "spell-list.instant" }).into()),
        ("magic", magic.into()),
        ("wait", waits.join(" / ").into()),
        ("cost", format!("{mana} / {}", spell.soul).into()),
        ("level", spell.level.into()),
        ("premium", tr(if spell.is_premium { "spell-list.yes" } else { "spell-list.no" }).into()),
    ])
}

#[cfg(test)]
mod tests;
