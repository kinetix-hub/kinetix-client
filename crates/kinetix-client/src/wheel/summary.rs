// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Everything that a wheel gives, added up, in the lists at its side.

use std::mem::discriminant;

use kinetix_ui::Value;

use super::board::{self, BOARD, DOMAINS};
use super::mods::{Effect, Element};
use super::perks::{self, AUGMENTATIONS, Gain, LIFE_LEECH, MANA_LEECH, SPECIALS, VESSEL};
use super::words::Words;

/// Resistances of gems add up to this at most.
const MOST_RESISTANCE: f64 = 30.0;
/// A name with more letters than these does not fit beside what it gives.
const MOST_LETTERS: usize = 24;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    pub text: String,
    pub value: String,
    pub help: String,
    /// The name of its picture.
    pub icon: &'static str,
    /// Below a title.
    pub is_inner: bool,
}

impl Line {
    fn new(text: String, value: String) -> Self {
        Self { text, value, ..Self::default() }
    }

    fn helped(self, help: String) -> Self {
        Self { help, ..self }
    }

    fn shown(self) -> Value {
        Value::map([
            ("text", self.text.into()),
            ("value", self.value.into()),
            ("help", self.help.into()),
            ("icon", self.icon.into()),
            ("is-inner", self.is_inner.into()),
        ])
    }
}

/// The lists one after the other, with a line between them.
fn shown(groups: impl IntoIterator<Item = Vec<Line>>) -> Value {
    let mut all = Vec::new();
    for group in groups {
        if !group.is_empty() && !all.is_empty() {
            all.push(Value::map([("is-line", true.into())]));
        }
        all.extend(group.into_iter().map(Line::shown));
    }
    Value::List(all)
}

fn by_name(mut lines: Vec<Line>) -> Vec<Line> {
    lines.sort_by(|one, other| one.text.cmp(&other.text));
    lines
}

/// What the gems give, added up.
#[derive(Debug, Default)]
struct Sums {
    /// Hit points, mana and capacity.
    stats: [f64; 3],
    mitigation: f64,
    dodge: f64,
    critical: f64,
    mana_leech: f64,
    life_leech: f64,
    momentum: f64,
    resistances: Vec<(Element, f64)>,
    spells: Vec<(u16, Gain)>,
}

fn add(one: Gain, other: Gain) -> Gain {
    match (one, other) {
        (Gain::Damage(one), Gain::Damage(other)) => Gain::Damage(one + other),
        (Gain::Healing(one), Gain::Healing(other)) => Gain::Healing(one + other),
        (Gain::CriticalDamage(one), Gain::CriticalDamage(other)) => Gain::CriticalDamage(one + other),
        (Gain::Cooldown(one), Gain::Cooldown(other)) => Gain::Cooldown(one + other),
        (Gain::Targets(one), Gain::Targets(other)) => Gain::Targets(one + other),
        (Gain::Range(one), Gain::Range(other)) => Gain::Range(one + other),
        (one, _) => one,
    }
}

impl Sums {
    fn of(effects: &[Effect]) -> Self {
        let mut sums = Self::default();
        for effect in effects {
            match *effect {
                Effect::Health(more) => sums.stats[0] += more,
                Effect::Mana(more) => sums.stats[1] += more,
                Effect::Capacity(more) => sums.stats[2] += more,
                Effect::Mitigation(more) => sums.mitigation += more,
                Effect::Dodge(more) => sums.dodge += more,
                Effect::CriticalDamage(more) => sums.critical += more,
                Effect::LifeLeech(more) => sums.life_leech += more,
                Effect::ManaLeech(more) => sums.mana_leech += more,
                Effect::Momentum(more) => sums.momentum += more,
                Effect::Mastery(..) => {}
                Effect::Resistance(element, more) => {
                    match sums.resistances.iter_mut().find(|(own, _)| *own == element) {
                        Some((_, sum)) => *sum += more,
                        None => sums.resistances.push((element, more)),
                    }
                }
                Effect::Spell(spell, gain) => {
                    let is_same =
                        |own: &&mut (u16, Gain)| own.0 == spell && discriminant(&own.1) == discriminant(&gain);
                    match sums.spells.iter_mut().find(is_same) {
                        Some((_, sum)) => *sum = add(*sum, gain),
                        None => sums.spells.push((spell, gain)),
                    }
                }
            }
        }
        sums.resistances.sort_by_key(|(element, _)| *element);
        sums
    }
}

fn icon_of(gain: Gain) -> &'static str {
    match gain {
        Gain::Targets(_) => "targets",
        Gain::Cooldown(_) => "cooldown",
        Gain::Range(_) => "range",
        Gain::CriticalDamage(_) => "critical",
        _ => "power",
    }
}

impl Words<'_> {
    /// Hit points, mana, capacity and mitigation in thousandths of a percent, of every point.
    fn dedication(&self) -> [u32; 4] {
        let each = BOARD
            .iter()
            .zip(self.points)
            .map(|(slice, points)| perks::given(slice.small, self.vocation, (*points).into()));
        each.fold([0; 4], |[a, b, c, d], [e, f, g, h]| [a + e, b + f, c + g, d + h])
    }

    fn stat_lines(&self, sums: &Sums) -> Vec<Line> {
        let [health, mana, capacity, mitigation] = self.dedication();
        let [more_health, more_mana, more_capacity] = sums.stats;
        let whole = |name: &str, own: u32, more: f64| {
            Line::new(self.text(name), format!("+{}", self.interface.number((f64::from(own) + more).round())))
        };
        let mitigation = mitigation + (sums.mitigation * 1000.0).round() as u32;
        vec![
            whole("summary.health", health, more_health),
            whole("summary.mana", mana, more_mana),
            whole("summary.capacity", capacity, more_capacity),
            Line::new(self.text("summary.mitigation"), self.mitigation(mitigation))
                .helped(self.text("summary.mitigation-hint")),
        ]
    }

    /// Those of a full slice that are not about a spell.
    fn special_lines(&self) -> Vec<Line> {
        let own = SPECIALS.into_iter().filter(|perk| self.count(*perk) > 0);
        by_name(own.map(|perk| self.perk_line(perk)).collect())
    }

    fn augmentation_lines(&self) -> Vec<Line> {
        let own = AUGMENTATIONS.iter().map(|one| one.perk).filter(|perk| self.count(*perk) > 0);
        by_name(own.map(|perk| self.perk_line(perk)).collect())
    }

    fn leech_lines(&self) -> Vec<Line> {
        let own = [MANA_LEECH, LIFE_LEECH].into_iter().filter(|perk| self.count(*perk) > 0);
        by_name(own.map(|perk| self.perk_line(perk)).collect())
    }

    fn perk_line(&self, perk: perks::Perk) -> Line {
        let count = self.count(perk);
        let help = match perks::augmentation(perk) {
            Some(own) => {
                let about = self.about(perk);
                let mut told: Vec<_> = (!about.is_empty()).then_some(about).into_iter().collect();
                told.push(format!("I: {}", self.gains(own.first)));
                if count > 1 {
                    told.push(format!("II: {}", self.gains(own.second)));
                }
                told.join("\n")
            }
            None if [MANA_LEECH, LIFE_LEECH].contains(&perk) => String::new(),
            None => self.about(perk),
        };
        Line::new(self.perk(perk, MOST_LETTERS), self.tally(perks::tally(perk, count))).helped(help)
    }

    fn mastery_line(&self, domain: board::Domain, points: u32) -> Option<Line> {
        let line =
            Line::new(self.with("summary.mastery", &[("name", self.large(domain).into())]), self.signed(points.into()));
        (points > 0).then(|| line.helped(self.text("summary.mastery-hint")))
    }

    fn board_mastery_lines(&self) -> Vec<Line> {
        by_name(DOMAINS.into_iter().filter_map(|of| self.mastery_line(of, self.board_mastery(of))).collect())
    }

    fn gem_mastery_lines(&self) -> Vec<Line> {
        by_name(DOMAINS.into_iter().filter_map(|of| self.mastery_line(of, self.gem_mastery(of))).collect())
    }

    fn large_lines(&self) -> Vec<Line> {
        let line = |domain| {
            let stage = board::stage(self.reached(domain));
            Line::new(self.large(domain), self.text(&format!("summary.stage-{stage}"))).helped(self.large_text(domain))
        };
        DOMAINS.into_iter().map(line).collect()
    }

    /// Of the stages of the large perks.
    fn stage_damage(&self) -> u32 {
        let stage = |domain| usize::from(board::stage(self.reached(domain)));
        DOMAINS.into_iter().filter_map(|domain| perks::STAGE_DAMAGE.get(stage(domain))).sum()
    }

    fn damage_line(&self, damage: u32) -> Line {
        Line::new(self.text("summary.damage"), self.signed(damage.into()))
    }

    fn momentum_line(&self, sums: &Sums) -> Option<Line> {
        let line = Line::new(self.text("summary.momentum"), self.share(sums.momentum));
        (sums.momentum > 0.0).then(|| line.helped(self.text("summary.momentum-hint")))
    }

    fn spell_lines(&self, sums: &Sums) -> Vec<Line> {
        let line = |(spell, gain): &(u16, Gain)| {
            let value = match *gain {
                Gain::Targets(number) | Gain::Range(number) => self.signed(number),
                Gain::Cooldown(seconds) => format!("{}s", self.signed(seconds)),
                Gain::Damage(share) | Gain::Healing(share) | Gain::CriticalDamage(share) => self.share(share),
                _ => String::new(),
            };
            let line = Line::new(self.spell(*spell), value).helped(self.gain(*gain));
            Line { icon: icon_of(*gain), ..line }
        };
        by_name(sums.spells.iter().map(line).collect())
    }

    /// Dodging, critical hits and leeches.
    fn fight_lines(&self, sums: &Sums) -> Vec<Line> {
        let board = |perk| match perks::tally(perk, self.count(perk)) {
            perks::Tally::Share(hundredths) => f64::from(hundredths) / 100.0,
            _ => 0.0,
        };
        let all = [
            ("summary.dodge", sums.dodge),
            ("summary.critical-damage", sums.critical),
            ("summary.mana-leech", sums.mana_leech + board(MANA_LEECH)),
            ("summary.life-leech", sums.life_leech + board(LIFE_LEECH)),
        ];
        let own = all.into_iter().filter(|(_, share)| *share > 0.0);
        own.map(|(name, share)| Line::new(self.text(name), self.share(share))).collect()
    }

    fn resistance_lines(&self, sums: &Sums) -> Vec<Line> {
        let line = |(element, share): &(Element, f64)| {
            let element = self.interface.translate(&format!("elements.{}", element.key()), &[]);
            let name = self.with("summary.resistance", &[("element", element.into())]);
            Line { is_inner: true, ..Line::new(name, self.share(share.min(MOST_RESISTANCE))) }
        };
        let title = Line::new(self.text("summary.resistances"), String::new());
        let all: Vec<_> = sums.resistances.iter().filter(|(_, share)| *share != 0.0).map(line).collect();
        if all.is_empty() { all } else { [title].into_iter().chain(all).collect() }
    }

    /// What only the gems give, and how many vessels are open.
    fn vessel_lines(&self, sums: &Sums) -> Vec<Line> {
        let open = self.count(VESSEL).into();
        let mut lines: Vec<_> = (open > 0).then(|| self.damage_line(open)).into_iter().collect();
        lines.extend(self.momentum_line(sums));
        lines.extend(self.gem_mastery_lines());
        lines.extend(self.spell_lines(sums));
        let shares = [
            ("summary.dodge", sums.dodge),
            ("summary.critical-damage", sums.critical),
            ("summary.life-leech", sums.life_leech),
            ("summary.mana-leech", sums.mana_leech),
            ("summary.mitigation", sums.mitigation),
        ];
        let own = shares.into_iter().filter(|(_, share)| *share > 0.0);
        lines.extend(own.map(|(name, share)| Line::new(self.text(name), self.share(share))));
        let stats = ["summary.health", "summary.mana", "summary.capacity"].into_iter().zip(sums.stats);
        let own = stats.filter(|(_, more)| *more > 0.0);
        lines.extend(own.map(|(name, more)| Line::new(self.text(name), self.signed(more.round()))));
        lines.extend(self.resistance_lines(sums));
        lines
    }

    /// The lists at the side: one for each part of the wheel, and everything together.
    pub fn summary(&self) -> Value {
        let sums = Sums::of(self.effects);
        let damage = self.stage_damage();
        let all_damage = damage + u32::from(self.count(VESSEL));
        let mut large = self.large_lines();
        let gem_and_large = self.gem_mastery_lines().into_iter().chain(large.clone()).collect();
        large.push(self.damage_line(damage));
        let first: Vec<_> = (all_damage > 0)
            .then(|| self.damage_line(all_damage))
            .into_iter()
            .chain(self.momentum_line(&sums))
            .collect();
        let stats = self.stat_lines(&sums).into_iter().chain(self.fight_lines(&sums)).collect();
        let spells = self.augmentation_lines().into_iter().chain(self.spell_lines(&sums)).collect();
        let conviction =
            [self.special_lines(), self.augmentation_lines(), self.leech_lines(), self.board_mastery_lines()];
        Value::map([
            ("small", shown([self.stat_lines(&Sums::default())])),
            ("medium", shown(conviction)),
            ("vessels", shown([self.vessel_lines(&sums)])),
            ("large", shown([large])),
            (
                "all",
                shown([
                    first,
                    stats,
                    self.special_lines(),
                    spells,
                    gem_and_large,
                    self.resistance_lines(&sums),
                    self.board_mastery_lines(),
                ]),
            ),
        ])
    }
}
