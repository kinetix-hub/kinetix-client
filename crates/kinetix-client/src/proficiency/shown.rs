// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the window of a weapon shows, and the button beside the life and the mana.

use kinetix_protocol::PerkWork;
use kinetix_ui::{Interface, Value};

use super::shaping::{self, MOST_SHAPED};
use super::tree::{Learned, share};
use super::words::{Seen, Words};
use super::{Masteries, UNKNOWN, perks, thing};
use crate::game::Game;
use crate::wares::vocation;

/// Levels that the window has room for.
const MOST_LEVELS: usize = 7;
/// The sides of the button beside the life, in the order in which what was done goes around it.
const AROUND: [f64; 4] = [15.0, 14.0, 15.0, 14.0];

fn of_all(interface: &Interface, now: u32, all: u32) -> String {
    format!("{} / {}", interface.number(now.into()), interface.number(all.into()))
}

impl Masteries {
    /// How far the character is with what it holds.
    pub(super) fn told_held(&self, game: &Game, interface: &Interface) -> Value {
        let Some((weapon, experience, may_pick)) = self.held else { return Value::Nil };
        let learned = weapon
            .and_then(|weapon| Learned::of(weapon, self.known.get(&weapon), &game.appearances, &game.proficiencies));
        let step = learned.map(|learned| learned.step_at(experience));
        let mut hint = interface.translate("proficiency.held.hint", &[]);
        if let Some((_, to)) = step {
            let text = of_all(interface, experience, to);
            let progress = interface.translate("proficiency.held.progress", &[("text", text.into())]);
            hint = format!("{hint}\n\n{progress}");
        }
        let mut left = step.map_or(0.0, |(from, to)| share(experience, from, to)) / 100.0 * AROUND.iter().sum::<f64>();
        let [top, right, bottom, side] = AROUND.map(|length| {
            let part = left.clamp(0.0, length);
            left -= length;
            part.round().into()
        });
        Value::map([
            ("may-pick", may_pick.into()),
            ("has-weapon", learned.is_some().into()),
            ("top", top),
            ("right", right),
            ("bottom", bottom),
            ("left", side),
            ("hint", hint.into()),
        ])
    }

    /// The parts of the window.
    pub(super) fn told(&self, words: &Words<'_>, game: &Game) -> Vec<(&'static str, Value)> {
        let learned =
            self.weapon.and_then(|weapon| Learned::of(weapon, self.skill(), &game.appearances, &game.proficiencies));
        vec![
            ("weapon", self.told_weapon(learned.as_ref(), words, game)),
            ("levels", self.told_levels(learned.as_ref(), words)),
            ("room", (learned.is_none_or(|learned| learned.tree.levels.len() < MOST_LEVELS)).into()),
            ("work", self.told_work(learned.as_ref(), words)),
            ("foot", self.told_foot(words)),
        ]
    }

    fn told_weapon(&self, learned: Option<&Learned<'_>>, words: &Words<'_>, game: &Game) -> Value {
        let number = |number: u32| words.interface.number(number.into());
        let Some(learned) = learned else {
            return Value::map([
                ("name", words.text("none").into()),
                ("level", 0_u32.into()),
                ("text", of_all(words.interface, 0, 0).into()),
                ("left", words.with("left", &[("amount", number(0).into())]).into()),
                ("share", 0.0.into()),
            ]);
        };
        let market = game.appearances.trade(learned.weapon).market;
        let own = vocation(game.state.standing().vocation);
        let can_use = market.is_none_or(|market| {
            game.state.player().level >= market.level
                && (market.vocations == 0 || market.vocations >> (own % 8) & 1 == 1)
        });
        let (experience, (_, next), is_mastered) = (learned.experience(), learned.step(), learned.is_mastered());
        let left = match is_mastered {
            true => words.text("mastered"),
            false => words.with("left", &[("amount", number(next.saturating_sub(experience)).into())]),
        };
        Value::map([
            ("name", game.appearances.name(learned.weapon).into()),
            ("id", u32::from(learned.weapon).into()),
            ("thing", thing(learned.weapon)),
            ("about", self.about.as_str().into()),
            ("level", (learned.level().min(MOST_LEVELS) as u32).into()),
            ("shine", if is_mastered { "gold" } else { "silver" }.into()),
            ("text", of_all(words.interface, experience, next).into()),
            ("left", left.into()),
            ("share", share(experience, 0, learned.mastery()).into()),
            ("of-all", of_all(words.interface, experience, learned.mastery()).into()),
            ("is-away", (!can_use).into()),
        ])
    }

    fn told_levels(&self, learned: Option<&Learned<'_>>, words: &Words<'_>) -> Value {
        let Some(learned) = learned else { return Value::List([].into()) };
        let (reached, experience) = (learned.level(), learned.experience());
        let star = if learned.is_mastered() { "active" } else { "silver" };
        let skill = learned.skill;
        let level = |(((perks, share), need), at): (((&Vec<_>, f64), u32), u8)| {
            let is_reached = usize::from(at) < reached;
            let had_one = skill.is_some_and(|skill| skill.picked.iter().any(|(level, _)| *level == at));
            let is_locked = is_reached && had_one && !self.means.can_edit;
            let seen = |(perk, place): (&kinetix_assets::Perk, u8)| {
                let at = (at, place);
                let shaped = skill.and_then(|skill| skill.shaped.iter().find(|one| one.at == at));
                let perk = shaped.map_or(*perk, |one| perks::option(one.option, one.rank).unwrap_or(UNKNOWN));
                let rank = shaped.map(|one| one.rank);
                Seen {
                    perk,
                    rank,
                    is_active: self.picks.contains(&at),
                    is_chosen: self.chosen == Some(at),
                    is_locked,
                    at,
                }
            };
            let all: Vec<Seen> = perks.iter().zip(0..).map(seen).collect();
            let picked = all.iter().find(|one| one.is_active);
            Value::map([
                ("share", share.into()),
                ("star", if is_reached { star } else { "dark" }.into()),
                ("hint", of_all(words.interface, experience, need).into()),
                ("about", picked.map(|one| words.about(&one.perk)).unwrap_or_default().into()),
                ("has-pick", picked.is_some().into()),
                ("perks", Value::List(all.iter().map(|one| words.told(one)).collect())),
            ])
        };
        let levels = learned.tree.levels.iter().zip(learned.shares()).zip(learned.needs()).zip(0..);
        Value::List(levels.take(MOST_LEVELS).map(level).collect())
    }

    fn told_work(&self, learned: Option<&Learned<'_>>, words: &Words<'_>) -> Value {
        let is_shaped = self.shaped().is_some();
        let count = self.skill().map_or(0, |skill| skill.shaped.len());
        let price = self.chosen.and_then(|_| shaping::cost(PerkWork::Shape, count, 0)).filter(|_| !is_shaped);
        let most = [("count", (MOST_SHAPED as u32).into()), ("rank", u32::from(perks::MOST_RANK).into())];
        Value::map([
            ("is-shaped", is_shaped.into()),
            ("why", words.why_not(learned, self.chosen, &self.means).into()),
            ("price", words.price(price, &self.means)),
            ("help", words.with("shaping-help", &most).into()),
        ])
    }

    fn told_foot(&self, words: &Words<'_>) -> Value {
        let why_not_reset = match (self.means.can_edit, self.picks.is_empty()) {
            (false, _) => words.text("why.zone"),
            (true, true) => words.text("foot.no-picks"),
            (true, false) => String::new(),
        };
        Value::map([
            ("dust", (self.means.dust as f64).into()),
            ("is-dirty", self.is_dirty().into()),
            ("why-not-reset", why_not_reset.into()),
        ])
    }
}
