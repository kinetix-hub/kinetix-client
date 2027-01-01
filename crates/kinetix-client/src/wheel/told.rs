// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How a mod is told: its name, what it gives in a grade, and its picture.

use kinetix_ui::Value;

use super::mods::{self, Effect};
use super::perks::Gain;
use super::words::Words;

/// One of the mods, basic or supreme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mod {
    pub is_supreme: bool,
    pub number: u8,
}

/// Supreme mods are counted from here when they go through the window.
const SUPREME_FROM: usize = 1000;

impl Mod {
    /// The one in this place of a gem.
    pub fn at(place: usize, number: u8) -> Self {
        Self { is_supreme: place == mods::SUPREME, number }
    }

    pub fn code(self) -> usize {
        usize::from(self.number) + if self.is_supreme { SUPREME_FROM } else { 0 }
    }

    pub fn of_code(code: usize) -> Option<Self> {
        let (is_supreme, number) = (code >= SUPREME_FROM, code % SUPREME_FROM);
        Some(Self { is_supreme, number: u8::try_from(number).ok()? })
    }

    /// Its picture over the one of a grade. Without color while the grade was not reached.
    pub fn picture(self, grade: u8, hint: String, is_reached: bool) -> Value {
        Value::map([
            ("grade", u32::from(grade).into()),
            ("number", u32::from(self.number).into()),
            ("code", (self.code() as f64).into()),
            ("is-supreme", self.is_supreme.into()),
            ("is-basic", (!self.is_supreme).into()),
            ("tone", if is_reached { "" } else { "-grey" }.into()),
            ("hint", hint.into()),
        ])
    }
}

impl Words<'_> {
    fn mod_line(&self, effect: Effect) -> String {
        let line = |amount: String, key: &str| format!("{amount} {}", self.text(key));
        match effect {
            Effect::Resistance(element, share) => {
                let element = self.interface.translate(&format!("elements.{}", element.key()), &[]);
                format!("{} {}", self.share(share), self.with("mods.resistance", &[("element", element.into())]))
            }
            Effect::Health(more) => line(self.signed(more.round()), "summary.health"),
            Effect::Mana(more) => line(self.signed(more.round()), "summary.mana"),
            Effect::Capacity(more) => line(self.signed(more.round()), "summary.capacity"),
            Effect::Mitigation(share) => line(self.share(share), "summary.mitigation"),
            Effect::Dodge(share) => line(self.share(share), "summary.dodge"),
            // The line for a spell is shorter here than in the slices.
            Effect::CriticalDamage(share) | Effect::Spell(_, Gain::CriticalDamage(share)) => {
                line(self.share(share), "summary.critical-damage")
            }
            Effect::LifeLeech(share) => line(self.share(share), "summary.life-leech"),
            Effect::ManaLeech(share) => line(self.share(share), "summary.mana-leech"),
            Effect::Momentum(share) => line(self.share(share), "summary.momentum"),
            Effect::Mastery(domain, points) => format!("{} {}", self.signed(points.into()), self.large(domain)),
            Effect::Spell(_, gain) => self.gain(gain),
        }
    }

    fn mod_effects(&self, of: Mod, grade: u8) -> Vec<Effect> {
        if of.is_supreme { mods::supreme(of.number, grade) } else { mods::basic(of.number, grade, self.vocation) }
    }

    /// What it gives in a grade, with a line for each thing.
    pub fn mod_text(&self, of: Mod, grade: u8) -> String {
        let lines = self.mod_effects(of, grade).into_iter().map(|effect| self.mod_line(effect));
        lines.collect::<Vec<_>>().join("\n")
    }

    /// Only supreme mods have one.
    pub fn mod_name(&self, of: Mod) -> String {
        let effect = self.mod_effects(of, 0).first().copied().filter(|_| of.is_supreme);
        match effect {
            Some(Effect::Dodge(_)) => self.text("summary.dodge"),
            Some(Effect::CriticalDamage(_)) => self.text("summary.critical-damage"),
            Some(Effect::LifeLeech(_)) => self.text("summary.life-leech"),
            Some(Effect::ManaLeech(_)) => self.text("summary.mana-leech"),
            Some(Effect::Mastery(..)) => self.text("perk.p46"),
            Some(Effect::Spell(spell, _)) => self.with("perk.augmented-short", &[("name", self.spell(spell).into())]),
            _ => String::new(),
        }
    }

    /// What it gives, after its name when what it gives does not say what it is about.
    pub fn mod_about(&self, of: Mod, grade: u8) -> String {
        let text = self.mod_text(of, grade);
        match self.mod_effects(of, 0).first() {
            Some(Effect::Mastery(..) | Effect::Spell(..)) => format!("{}\n{text}", self.mod_name(of)),
            _ => text,
        }
    }

    /// Whether what was typed is somewhere in what is told of these mods.
    pub fn is_sought(&self, sought: &str, all: impl Iterator<Item = (Mod, u8)>) -> bool {
        let sought = sought.to_lowercase();
        let told = all.map(|(of, grade)| {
            format!("{} {}", self.mod_name(of), self.mod_text(of, grade)).replace('\n', " ").trim().to_lowercase()
        });
        sought.is_empty() || told.collect::<Vec<_>>().join(" ").contains(&sought)
    }
}
