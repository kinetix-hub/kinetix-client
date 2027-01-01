// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How what a wheel gives is told.

use kinetix_assets::Spells;
use kinetix_ui::{Interface, Value};

use super::board::{self, Domain, Points, Small};
use super::mods::Effect;
use super::perks::{self, Gain, Number, Perk, Tally};

/// A wheel as it is seen, and what is needed to tell of it.
pub struct Words<'a> {
    /// From 1 to 5.
    pub vocation: u8,
    pub points: &'a Points,
    /// What the gems in open vessels give.
    pub effects: &'a [Effect],
    pub interface: &'a Interface,
    pub spells: &'a Spells,
}

/// With no more than two decimals.
fn rounded(number: f64) -> f64 {
    (number * 100.0).round() / 100.0
}

impl Words<'_> {
    pub fn text(&self, key: &str) -> String {
        self.with(key, &[])
    }

    pub fn with(&self, key: &str, values: &[(&str, Value)]) -> String {
        self.interface.translate(&format!("wheel.{key}"), values)
    }

    /// With a sign also when it is good.
    pub fn signed(&self, number: f64) -> String {
        let number = rounded(number);
        let sign = if number > 0.0 { "+" } else { "" };
        format!("{sign}{}", self.interface.number(number))
    }

    /// With a sign also when there is none of it.
    pub fn signed_whole(&self, number: u32) -> String {
        format!("+{}", self.interface.number(number.into()))
    }

    pub fn share(&self, number: f64) -> String {
        format!("{}%", self.signed(number))
    }

    /// Always with two decimals.
    pub fn mitigation(&self, thousandths: u32) -> String {
        let hundredths = (thousandths + 5) / 10;
        let point = self.interface.number(0.5).chars().nth(1).unwrap_or('.');
        format!("{}{point}{:02}%", self.interface.number((hundredths / 100).into()), hundredths % 100)
    }

    pub fn tally(&self, tally: Tally) -> String {
        match tally {
            Tally::Share(hundredths) => self.share(f64::from(hundredths) / 100.0),
            Tally::Number(number) => self.signed(number.into()),
            Tally::Steps(steps) => if steps > 1 { "II" } else { "I" }.to_owned(),
            Tally::None => String::new(),
        }
    }

    pub fn spell(&self, id: u16) -> String {
        self.spells.get(id).map_or_else(|| id.to_string(), |spell| spell.name.clone())
    }

    /// Shorter when it would have more letters than these.
    pub fn perk(&self, perk: Perk, most: usize) -> String {
        let Some(augmentation) = perks::augmentation(perk) else { return self.text(&format!("perk.p{perk}")) };
        let name = match augmentation.spells {
            [spell] => self.spell(*spell),
            _ => self.text(&format!("perk.p{perk}")),
        };
        let whole = self.with("perk.augmented", &[("name", name.as_str().into())]);
        if whole.chars().count() <= most { whole } else { self.with("perk.augmented-short", &[("name", name.into())]) }
    }

    /// What a perk does. Empty for those of a single spell, whose two steps are told one by one.
    pub fn about(&self, perk: Perk) -> String {
        let is_of_spell = perks::augmentation(perk).is_some_and(|one| one.spells.len() == 1);
        if is_of_spell {
            return String::new();
        }
        let amount = match perks::tally(perk, 1) {
            Tally::Share(hundredths) => self.interface.number(f64::from(hundredths) / 100.0),
            Tally::Number(number) => self.interface.number(number.into()),
            _ => String::new(),
        };
        self.with(&format!("perk-text.p{perk}"), &[("amount", amount.into())])
    }

    pub fn gain(&self, gain: Gain) -> String {
        let plain =
            |key: &str, number: f64| self.with(key, &[("amount", self.interface.number(rounded(number)).into())]);
        let signed = |key: &str, number: f64| self.with(key, &[("amount", self.signed(number).into())]);
        match gain {
            Gain::Mana(mana) => signed("gain.mana", mana),
            Gain::Damage(share) => signed("gain.damage", share),
            Gain::Healing(share) => signed("gain.healing", share),
            Gain::Duration => self.text("gain.duration"),
            Gain::Targets(targets) => self.with("gain.targets", &[("count", Value::Number(targets))]),
            Gain::Cooldown(seconds) => signed("gain.cooldown", seconds),
            Gain::GroupCooldown(seconds) => signed("gain.group-cooldown", seconds),
            Gain::Area => self.text("gain.area"),
            Gain::Range(range) => plain("gain.range", range),
            Gain::LifeLeech(share) => plain("gain.life-leech", share),
            Gain::CriticalDamage(share) => plain("gain.critical-damage", share),
            Gain::CriticalChance(share) => plain("gain.critical-chance", share),
            Gain::Shape => self.text("gain.shape"),
            Gain::NextAttack(share) => signed("gain.next-attack", share),
        }
    }

    pub fn gains(&self, gains: &[Gain]) -> String {
        gains.iter().map(|gain| self.gain(*gain)).collect::<Vec<_>>().join("; ")
    }

    /// What so many points of a slice give, with a line for each thing.
    pub fn small(&self, small: Small, points: u32) -> String {
        let [health, mana, capacity, mitigation] = perks::given(small, self.vocation, points);
        let line = |amount: u32, key: &str| format!("+{} {}", self.interface.number(amount.into()), self.text(key));
        match small {
            Small::Health => line(health, "summary.health"),
            Small::Mana => line(mana, "summary.mana"),
            Small::HealthAndMana => format!("{}\n{}", line(health, "summary.health"), line(mana, "summary.mana")),
            Small::Capacity => line(capacity, "summary.capacity"),
            Small::Mitigation => {
                // So little that a third decimal is needed for a single point.
                let share = if points == 1 {
                    format!("{}%", self.interface.number(f64::from(mitigation) / 1000.0))
                } else {
                    self.mitigation(mitigation)
                };
                format!("{share} {}", self.text("summary.mitigation"))
            }
        }
    }

    pub fn large(&self, domain: Domain) -> String {
        self.text(&format!("large.p{}", perks::large(domain, self.vocation)))
    }

    /// What a large perk does, with its three stages where they are not the same.
    pub fn large_text(&self, domain: Domain) -> String {
        let large = perks::large(domain, self.vocation);
        let numbers = perks::numbers(large).iter().map(|number| match number {
            Number::Always(text) => (*text).to_owned(),
            Number::Each(texts) => texts.join("/"),
        });
        let values: Vec<_> = ["a", "b", "c", "d", "e"].into_iter().zip(numbers.map(Value::from)).collect();
        self.with(&format!("large-text.p{large}"), &values)
    }

    /// The points of a domain, and those that count as its own.
    pub fn reached(&self, domain: Domain) -> u32 {
        board::sum_of(self.points, domain) + self.board_mastery(domain) + self.gem_mastery(domain)
    }

    /// Of the slices of this domain that are full.
    pub fn board_mastery(&self, domain: Domain) -> u32 {
        let own = board::BOARD.iter().enumerate().filter(|(at, slice)| {
            slice.domain == domain && slice.perk(self.vocation) == perks::MASTERY && board::is_full(self.points, *at)
        });
        own.count() as u32 * perks::MASTERY_POINTS
    }

    pub fn gem_mastery(&self, domain: Domain) -> u32 {
        let own = self.effects.iter().filter_map(|effect| match effect {
            Effect::Mastery(of, points) if *of == domain => Some(*points),
            _ => None,
        });
        own.sum()
    }

    pub fn count(&self, perk: Perk) -> u8 {
        board::count(self.points, self.vocation, perk)
    }
}
