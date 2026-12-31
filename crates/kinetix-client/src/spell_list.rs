// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window that lists the spells of the game: which ones are seen, and all about the one that is chosen.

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

pub const WINDOW: &str = "spell-list";
const DATA: &str = "spell-list";
const TURNED: &str = "layout.spell-list.turned";
const PART: &str = "spell-list";
/// Only the spells of the character, or of its level, or that it learned. At first these are off.
const OWN: &str = "own-vocation";
const LEVEL: &str = "own-level";
const LEARNT: &str = "learnt";
/// By the number that the server gives them; the one of a promotion is ten more.
const VOCATIONS: [(Vocation, &str); 5] = [
    (Vocation::Knight, "knight"),
    (Vocation::Paladin, "paladin"),
    (Vocation::Sorcerer, "sorcerer"),
    (Vocation::Druid, "druid"),
    (Vocation::Monk, "monk"),
];
const KINDS: [(SpellGroup, &str); 3] =
    [(SpellGroup::Attack, "attack"), (SpellGroup::Healing, "healing"), (SpellGroup::Support, "support")];
/// What the player can turn. The other ones are on at first, and hide something when they are turned off.
const FILTERS: [&str; 15] = [
    OWN, "knight", "paladin", "sorcerer", "druid", "monk", "attack", "healing", "support", "instant", "rune", "free",
    "premium", LEVEL, LEARNT,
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

/// The spell whose picture is at this part of the data.
pub fn spell_at(path: &str, stage: &Stage) -> Option<u16> {
    path.strip_prefix(DATA)?.strip_prefix(".rows.")?;
    stage.number(&format!("{path}.number")).map(|number| number as u16)
}

/// What decides which spells are seen, besides the game.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Given {
    search: String,
    turned: Vec<&'static str>,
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
        self.is_stale |= matches!(
            message,
            Message::Spells(_) | Message::SpellChanges(_) | Message::Player(_) | Message::Standing(_)
        );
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
            search: stage.text(&format!("{DATA}.search")).trim().to_lowercase(),
            turned,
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
        let is_seen = |spell: &&Spell| is_seen(spell, given, state);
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

fn is_seen(spell: &Spell, given: &Given, state: &State) -> bool {
    let is_turned = |name: &str| given.turned.contains(&name);
    let of_vocation = || {
        if spell.vocations.is_empty() {
            return true;
        }
        if is_turned(OWN) {
            // Who has none yet sees all of them.
            return vocation_of(state).is_none_or(|own| spell.vocations.contains(&own));
        }
        VOCATIONS.iter().any(|(vocation, name)| spell.vocations.contains(vocation) && !is_turned(name))
    };
    // One of another kind is never hidden by these.
    let of_kind = || {
        let mut own = KINDS.iter().filter(|(kind, _)| [spell.group, spell.second_group].contains(kind)).peekable();
        own.peek().is_none() || own.any(|(_, name)| !is_turned(name))
    };
    let is_meant = |text: &str| text.to_lowercase().contains(&given.search);
    // The two without a picture are not in the list of the official client either.
    spell.icon.is_some()
        && of_vocation()
        && of_kind()
        && !is_turned(if spell.rune.is_some() { "rune" } else { "instant" })
        && !is_turned(if spell.is_premium { "premium" } else { "free" })
        && !(is_turned(LEVEL) && spell.level > state.player().level.into())
        && !(is_turned(LEARNT) && !state.knows(spell.id))
        && (is_meant(&spell.name) || is_meant(&spell.words))
}

/// As the official client writes it, which never uses hours.
fn time(milliseconds: i64) -> String {
    let milliseconds = milliseconds.max(0);
    let (minutes, rest) = (milliseconds / 60_000, milliseconds % 60_000);
    let seconds = rest as f64 / 1000.0;
    match (minutes, rest) {
        (0, _) => format!("{seconds}s"),
        (_, 0) => format!("{minutes}min"),
        _ => format!("{minutes}min {seconds}s"),
    }
}

/// What the window says of a spell, with what is different for this character.
fn about(spell: &Spell, state: &State, interface: &Interface) -> Value {
    let tr = |key: &str| interface.translate(key, &[]);
    let vocations = VOCATIONS.iter().filter(|(vocation, _)| spell.vocations.contains(vocation));
    let vocations: Vec<_> = vocations.map(|(_, name)| tr(&format!("spell-list.vocations.{name}"))).collect();
    let mut groups = Vec::new();
    let mut waits = vec![time(i64::from(spell.wait) * 1000 + state.change_of(spell.id, SpellPart::Wait))];
    let (first, second) = spell.group_waits;
    for (group, wait, part) in
        [(spell.group, first, SpellPart::GroupWait), (spell.second_group, second, SpellPart::SecondGroupWait)]
    {
        if let Some((_, name)) = GROUPS.iter().find(|(known, _)| *known == group) {
            groups.push(tr(&format!("actions.groups.{name}")));
            waits.push(time(i64::from(wait) * 1000 + state.change_of(spell.id, part)));
        }
    }
    let magic = match spell.element {
        Some(element) => tr(&format!("elements.{element}")),
        None if spell.is_of_weapon => tr("spell-list.variable"),
        None => "-".to_owned(),
    };
    let mana = (i64::from(spell.mana) + state.change_of(spell.id, SpellPart::Mana)).max(0);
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
