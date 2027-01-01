// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The archive of the spells and runes: all that the game tells about each one, and what it looks like.

use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use kinetix_assets::{Previews, Scale, Source, Spell, Spells, Vocation};
use kinetix_protocol::{Message, SpellPart};
use kinetix_state::State;
use kinetix_ui::{Interface, Value};

use super::{CHOICE, DATA, put, take};
use crate::action_bars::can_cast;
use crate::spell_list::filter::{FILTERS, Filter, LEARNT, LEVEL, OWN};
use crate::spell_list::{VOCATIONS, changes_spells, group_name, groups, magic, mana, open_spells, time};
use crate::stage::Stage;

/// After the pointer leaves the filter it closes, as in the official client.
const LEAVES: Duration = Duration::from_millis(400);
/// How often it is looked at while the filter is open.
const LOOKS: Duration = Duration::from_millis(100);
/// A box that turns all of the others of its part.
const ALL: [(&str, &[&str]); 2] = [
    ("all-vocations", &["druid", "knight", "paladin", "sorcerer", "monk"]),
    ("all-groups", &["attack", "healing", "support"]),
];

/// What is read only when the page is seen.
struct Files {
    spells: Rc<Spells>,
    previews: Previews,
}

impl Files {
    fn open(root: &Path) -> Self {
        let previews = Previews::open(&root.join("assets/spell-previews.json"));
        let previews = previews.inspect_err(|error| eprintln!("what the spells look like is not known: {error}"));
        Self { spells: open_spells(root), previews: previews.unwrap_or_default() }
    }
}

/// What the page shows comes from this.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Given {
    filter: Filter,
    language: String,
}

#[derive(Default)]
pub struct Archive {
    files: Option<Files>,
    given: Option<Given>,
    rows: Vec<u16>,
    chosen: Option<u16>,
    /// What the boxes of `ALL` were shown as.
    all: [bool; 2],
    /// When the filter closes, if the pointer does not come back.
    closes: Option<Instant>,
    looks: Option<Instant>,
    /// Something of the character is another.
    is_stale: bool,
}

fn choice(name: &str) -> String {
    format!("{CHOICE}.archive.{name}")
}

fn data(name: &str) -> String {
    format!("{DATA}.archive.{name}")
}

fn is_on_at_first(name: &str) -> bool {
    ![OWN, LEVEL, LEARNT].contains(&name)
}

impl Archive {
    fn open(&mut self, stage: &mut Stage) {
        for name in FILTERS {
            stage.change(&choice(&format!("filter.{name}")), is_on_at_first(name).into());
        }
        self.all = [true; 2];
        for (name, _) in ALL {
            stage.change(&choice(&format!("filter.{name}")), true.into());
        }
        stage.change(&choice("tab"), "combat".into());
    }

    pub fn hear(&mut self, message: &Message) {
        self.is_stale |= changes_spells(message);
    }

    /// Shows what the player wants to see. `spell` is one that another window asked for.
    pub fn update(&mut self, now: Instant, spell: Option<u16>, state: &State, stage: &mut Stage) {
        if self.files.is_none() {
            self.files = Some(Files::open(stage.root()));
        }
        if self.given.is_none() {
            self.open(stage);
        }
        self.follow_all(stage);
        self.close_filter(now, stage);
        let is_turned = |name: &&str| stage.is_true(&choice(&format!("filter.{name}"))) != is_on_at_first(name);
        let filter = Filter {
            search: stage.text(&choice("search")).to_lowercase(),
            turned: FILTERS.into_iter().filter(is_turned).collect(),
        };
        let Some(files) = &self.files else { return };
        let given = Given { filter, language: stage.interface.language().to_owned() };
        let is_new = std::mem::take(&mut self.is_stale) || self.given.as_ref() != Some(&given);
        if is_new {
            let seen: Vec<_> = files.spells.iter().filter(|spell| given.filter.sees(spell, state)).collect();
            self.rows = seen.iter().map(|spell| spell.id).collect();
            put(stage, &data("rows"), Value::List(seen.iter().map(|spell| row(spell, state)).collect()));
            self.given = Some(given);
        }
        let chosen = spell.or_else(|| stage.number(&choice("chosen")).map(|number| number as u16));
        let chosen = chosen.filter(|chosen| self.rows.contains(chosen)).or_else(|| self.rows.first().copied());
        if is_new || chosen != self.chosen {
            let spell = chosen.and_then(|chosen| files.spells.get(chosen));
            let about = spell.map_or(Value::Nil, |spell| about(spell, &files.previews, state, &stage.interface));
            put(stage, &choice("chosen"), chosen.map_or(Value::Nil, super::number));
            put(stage, &data("about"), about);
            if spell.is_none_or(|spell| spell.rune.is_none()) && stage.text(&choice("tab")) == "rune" {
                stage.change(&choice("tab"), "combat".into());
            }
            self.chosen = chosen;
        }
        if take(stage, "assigns").is_some()
            && let Some(chosen) = self.chosen
        {
            stage.change(&format!("{CHOICE}.assigned"), super::number(chosen));
        }
    }

    /// A box that is for all of them turns each one, and is on when each one is.
    fn follow_all(&mut self, stage: &mut Stage) {
        for ((name, parts), shown) in ALL.into_iter().zip(&mut self.all) {
            let path = choice(&format!("filter.{name}"));
            let parts: Vec<_> = parts.iter().map(|part| choice(&format!("filter.{part}"))).collect();
            let wanted = stage.is_true(&path);
            if wanted != *shown {
                for part in &parts {
                    stage.change(part, wanted.into());
                }
            }
            *shown = parts.iter().all(|part| stage.is_true(part));
            put(stage, &path, (*shown).into());
        }
    }

    fn close_filter(&mut self, now: Instant, stage: &mut Stage) {
        let path = choice("filters");
        if !stage.is_true(&path) {
            (self.closes, self.looks) = (None, None);
            return;
        }
        if stage.interface.area(".archive-filter:hover").is_some() {
            self.closes = None;
        } else if *self.closes.get_or_insert(now + LEAVES) <= now {
            stage.change(&path, false.into());
        }
        self.looks = Some(now + LOOKS);
    }

    /// What the chosen spell looks like, while it is on the screen.
    pub fn show_preview(&self, is_seen: bool, stage: &mut Stage) {
        let is_seen = is_seen && stage.text(&choice("tab")) == "combat";
        let preview = self.files.as_ref().zip(self.chosen).filter(|_| is_seen);
        let preview = preview.and_then(|(files, chosen)| Some((chosen, files.previews.get(chosen)?)));
        let preview = preview.filter(|(_, preview)| !preview.steps.is_empty());
        let Some(pictures) = &mut stage.pictures else { return };
        match preview {
            Some((spell, preview)) => pictures.preview.show(spell, preview),
            None => pictures.preview.hide(),
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.looks
    }
}

fn row(spell: &Spell, state: &State) -> Value {
    Value::map([
        ("number", super::number(spell.id)),
        ("name", spell.name.as_str().into()),
        ("icon", spell.icon.map_or(Value::Nil, super::number)),
        ("dim", (!can_cast(spell, state)).into()),
    ])
}

fn vocations(of: &[Vocation], interface: &Interface) -> Value {
    let known = VOCATIONS.iter().filter(|(vocation, _)| of.contains(vocation));
    let one = |(_, name): &(Vocation, &str)| {
        let hint = interface.translate(&format!("spell-list.vocations.{name}"), &[]);
        Value::map([("name", (*name).into()), ("hint", hint.into())])
    };
    Value::List(known.map(one).collect())
}

fn cost(mana: i64, soul: u32) -> String {
    if soul > 0 { format!("{mana} / {soul}") } else { mana.to_string() }
}

/// A part of the words when there is nothing to tell.
fn or_none(text: String) -> Value {
    if text.is_empty() { "-".into() } else { text.into() }
}

/// What the page says of a spell. Of a rune, first what happens when it is used, and then how it is made.
fn about(spell: &Spell, previews: &Previews, state: &State, interface: &Interface) -> Value {
    let tr = |key: &str, values: &[(&str, Value)]| interface.translate(&format!("archive.{key}"), values);
    let level = |key: &str, level: u32| tr(key, &[("level", level.into())]);
    let wait = time(i64::from(spell.wait) * 1000 + state.change_of(spell.id, SpellPart::Wait));
    let (own_groups, own_waits) = groups(spell, state, interface);
    let made = Value::map([
        ("cost", cost(mana(spell, state), spell.soul).into()),
        ("group", or_none(own_groups.join(" / "))),
        ("wait", wait.clone().into()),
        ("group-wait", or_none(own_waits.join(" / "))),
        ("restriction", level("level", spell.level).into()),
        ("amount", spell.rune.as_ref().map_or(0, |rune| rune.amount).into()),
        ("vocations", vocations(&spell.vocations, interface)),
    ]);
    let used = match &spell.rune {
        Some(rune) => {
            let parts = [(rune.group, rune.group_waits.0), (rune.second_group, rune.group_waits.1)];
            let told = |(group, wait)| Some((group_name(group, interface)?, time(i64::from(wait) * 1000)));
            let (groups, waits): (Vec<_>, Vec<_>) = parts.into_iter().filter_map(told).unzip();
            let cost = if rune.mana > 0 { rune.mana.to_string() } else { "-".to_owned() };
            (cost, groups.join(" / "), time(i64::from(rune.wait) * 1000), waits.join(" / "))
        }
        None => {
            let mana = mana(spell, state);
            let cost = if mana == 0 && spell.soul == 0 { "-".to_owned() } else { cost(mana, spell.soul) };
            (cost, own_groups.join(" / "), wait, own_waits.join(" / "))
        }
    };
    let restriction = match &spell.rune {
        Some(rune) => level("magic-level", rune.magic),
        None if spell.level > 0 => level("level", spell.level),
        None => tr("no-restriction", &[]),
    };
    let source = match spell.source {
        Source::WheelOfDestiny => tr("source.wheel", &[]),
        Source::ThreeFoldPath => tr("source.path", &[]),
        Source::Level if spell.level <= 2 => tr("source.initial", &[]),
        Source::Level => tr("source.level", &[("level", interface.number(spell.level.into()).into())]),
    };
    let scale = |scale: &Scale| {
        let name = match scale {
            Scale::MagicLevel => "magic-level",
            Scale::FistSkill => "fist",
            Scale::WeaponSkills => "weapons",
            Scale::Weapon => "weapon",
            Scale::DistanceSkill => "distance",
            Scale::ShieldingSkill => "shielding",
            Scale::Other => return None,
        };
        Some(tr(&format!("scale.{name}"), &[]))
    };
    let scales: Vec<_> = spell.scales.iter().filter_map(scale).collect();
    let preview = previews.get(spell.id);
    let range = preview.map_or(0, |preview| preview.range);
    let dash = |number: u32| if number == 0 { Value::from("-") } else { number.into() };
    let used_by = spell.rune.as_ref().map_or(&spell.vocations, |rune| &rune.vocations);
    let (cost, group, wait, group_wait) = used;
    let tabs = ["combat", "additional", "rune"];
    let tabs = tabs.into_iter().take(if spell.rune.is_some() { 3 } else { 2 });
    Value::map([
        ("name", spell.name.as_str().into()),
        ("words", format!("{} {}", spell.words, spell.parameter.hint()).trim_end().into()),
        ("icon", spell.icon.map_or(Value::Nil, super::number)),
        ("vocations", vocations(used_by, interface)),
        ("premium", spell.is_premium.into()),
        ("restriction", restriction.into()),
        ("tabs", Value::List(tabs.map(Value::from).collect())),
        ("has-soul", (spell.rune.is_none() && spell.soul > 0).into()),
        ("cost", cost.into()),
        ("group", or_none(group)),
        ("power", dash(spell.power)),
        ("scales", or_none(scales.join(", "))),
        ("wait", wait.into()),
        ("group-wait", or_none(group_wait)),
        ("magic", magic(spell, interface).into()),
        ("range", dash(range.into())),
        ("has-preview", preview.is_some_and(|preview| !preview.steps.is_empty()).into()),
        ("source", source.into()),
        ("text", spell.about.as_str().into()),
        ("made", made),
    ])
}

#[cfg(test)]
mod tests;
