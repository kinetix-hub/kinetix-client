// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How perks are told.

use kinetix_assets::{Perk, Spells};
use kinetix_ui::{Interface, Value};

use super::perks::{self, augment, kind};

pub struct Words<'a> {
    pub interface: &'a Interface,
    pub spells: &'a Spells,
}

/// The kinds whose amount is a number, and not a share of something.
const WHOLE: [u8; 11] = [0, 1, 2, 3, 4, 18, 19, 20, 21, 22, 24];
const LAST_KIND: u8 = 33;

/// A perk with what is seen of it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Seen {
    pub perk: Perk,
    /// It is not the one that the weapon gives.
    pub rank: Option<u8>,
    pub is_active: bool,
    pub is_chosen: bool,
    /// It cannot be picked here.
    pub is_locked: bool,
    /// Its level and its place in it.
    pub at: (u8, u8),
}

impl Words<'_> {
    pub fn text(&self, key: &str) -> String {
        self.with(key, &[])
    }

    pub fn with(&self, key: &str, values: &[(&str, Value)]) -> String {
        self.interface.translate(&format!("proficiency.{key}"), values)
    }

    /// With no more than two decimals.
    pub fn number(&self, number: f64) -> String {
        self.interface.number((number * 100.0).round() / 100.0)
    }

    fn share(&self, part: f32) -> String {
        self.number(f64::from(part) * 100.0)
    }

    fn element(&self, number: u32) -> String {
        self.interface.translate(&format!("elements.{}", perks::element(number)), &[])
    }

    fn spell(&self, id: u32) -> String {
        let spell = u16::try_from(id).ok().and_then(|id| self.spells.get(id));
        spell.map_or_else(|| id.to_string(), |spell| spell.name.clone())
    }

    /// The best skill has a name of its own only in some kinds.
    fn key(perk: &Perk) -> String {
        let is_of_best = matches!(perk.kind, kind::OF_SKILL_TO_SPELLS | kind::OF_SKILL_TO_HEALING)
            && perks::skill(perk.of).is_none();
        if is_of_best { format!("best-{}", perk.kind) } else { format!("k{}", perk.kind) }
    }

    pub fn name(&self, perk: &Perk) -> String {
        let rune =
            || u16::try_from(perk.of).ok().and_then(|id| self.spells.get(id)).is_some_and(|it| it.rune.is_some());
        match perk.kind {
            kind::SPELL if rune() => self.text("name.rune"),
            0..=LAST_KIND => self.text(&format!("name.{}", Self::key(perk))),
            _ => self.text("name.unknown"),
        }
    }

    pub fn about(&self, perk: &Perk) -> String {
        if perk.kind > LAST_KIND {
            return String::new();
        }
        if perk.kind == kind::SPELL {
            return self.augment(perk);
        }
        let value = f64::from(perk.value);
        let amount = if WHOLE.contains(&perk.kind) { self.number(value) } else { self.share(perk.value) };
        let of = match perk.kind {
            kind::SKILL | kind::OF_SKILL_TO_ATTACK | kind::OF_SKILL_TO_SPELLS | kind::OF_SKILL_TO_HEALING => {
                let skill = perks::skill(perk.of);
                skill.map(|name| self.interface.translate(&format!("strength.skills.{name}"), &[])).unwrap_or_default()
            }
            kind::CLASS => self.text(&format!("class.c{}", perk.of)),
            kind::AT_RANGE => perk.of.to_string(),
            _ => self.element(perk.of),
        };
        let values = [("amount", amount.into()), ("of", of.into()), ("chance", self.share(perk.chance).into())];
        self.with(&format!("about.{}", Self::key(perk)), &values)
    }

    fn augment(&self, perk: &Perk) -> String {
        let sign = if perk.value < 0.0 { "" } else { "+" };
        let amount = match perk.augment {
            augment::CHAIN => self.number(perk.value.into()),
            augment::COOLDOWN => format!("{}s", self.number(perk.value.into())),
            _ => format!("{}%", self.share(perk.value)),
        };
        if perks::augment_place(perk.augment).is_none() {
            return String::new();
        }
        let values = [("amount", format!("{sign}{amount}").into()), ("name", self.spell(perk.of).into())];
        self.with(&format!("augment.a{}", perk.augment), &values)
    }

    /// A perk as its component shows it.
    pub fn told(&self, seen: &Seen) -> Value {
        let Seen { perk, rank, is_active, is_chosen, is_locked, at } = seen;
        let (name, about) = (self.name(perk), self.about(perk));
        let spell = || {
            let icon = u16::try_from(perk.of).ok().and_then(|id| self.spells.get(id)).and_then(|spell| spell.icon);
            icon.filter(|_| perk.kind == kind::SPELL).map(|icon| ("spell", u32::from(icon)))
        };
        let (sheet, cell) = perks::picture(perk).or_else(spell).unwrap_or(("none", 0));
        let augment = perks::augment_place(perk.augment).filter(|_| perk.kind == kind::SPELL);
        // Only behind what is picked.
        let light = match rank {
            _ if !is_active => "none",
            Some(_) => "shaped",
            None => "plain",
        };
        Value::map([
            ("sheet", sheet.into()),
            ("cell", cell.into()),
            ("tone", if *is_active { "on" } else { "off" }.into()),
            ("augment", augment.map_or(Value::Nil, Value::from)),
            ("has-augment", augment.is_some().into()),
            ("is-active", (*is_active).into()),
            ("is-chosen", (*is_chosen).into()),
            ("is-locked", (*is_locked).into()),
            ("is-shaped", rank.is_some().into()),
            ("rank", rank.map_or(Value::Nil, |rank| rank.to_string().into())),
            ("light", light.into()),
            ("code", code(*at).into()),
            ("hint", format!("{name}\n\n{about}").into()),
            ("name", name.into()),
            ("about", about.into()),
        ])
    }
}

/// The place of a perk in one number.
pub fn code((level, place): (u8, u8)) -> u32 {
    u32::from(level) << 8 | u32::from(place)
}

pub fn of_code(code: usize) -> Option<(u8, u8)> {
    Some((u8::try_from(code >> 8).ok()?, (code & 0xFF) as u8))
}
