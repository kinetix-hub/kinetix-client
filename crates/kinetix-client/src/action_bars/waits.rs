// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How long until each spell, each kind of spell and the things that are used on others can be used again.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use kinetix_assets::{Rune, Spell, SpellGroup};
use kinetix_protocol::{Message, Passive, PassiveState};

/// More than there are of spells. The server never tells of so many at once.
const MOST: usize = 512;
/// The seconds have a digit after the dot when a minute or less is left.
const SOON: Duration = Duration::from_secs(61);
const QUICK: Duration = Duration::from_millis(50);
const SLOW: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wait {
    pub until: Instant,
    pub whole: Duration,
}

impl Wait {
    fn new(time: u32, now: Instant) -> Self {
        let whole = Duration::from_millis(time.into());
        Self { until: now + whole, whole }
    }

    pub fn left(&self, now: Instant) -> Duration {
        self.until.saturating_duration_since(now)
    }

    /// How much of it is left, from 1 to 100.
    pub fn percent(&self, now: Instant) -> u32 {
        let share = self.left(now).as_secs_f64() / self.whole.as_secs_f64().max(0.001);
        (share * 100.0).ceil().clamp(1.0, 100.0) as u32
    }

    // ASSUMED(15.40): seconds with one digit after the dot, because the official client hides the text "0.0". From one
    // minute on, minutes and seconds.
    pub fn text(&self, now: Instant) -> String {
        let left = self.left(now);
        match left.as_secs() {
            0..60 => format!("{:.1}", left.as_secs_f64()),
            seconds => format!("{}:{:02}", seconds / 60, seconds % 60),
        }
    }
}

/// When something that helps by itself can do it again.
#[derive(Debug, Clone, Copy)]
struct Rest {
    /// The character has it.
    is_there: bool,
    told: Instant,
    left: Duration,
    whole: Duration,
    /// The time only passes in some places.
    runs: bool,
}

impl Rest {
    fn new(state: PassiveState, now: Instant) -> Self {
        let of = |seconds: u32| Duration::from_secs(seconds.into());
        match state {
            PassiveState::Wait { left, whole, runs } => {
                Self { is_there: whole > 0, told: now, left: of(left), whole: of(whole), runs }
            }
            PassiveState::Count { most, .. } => {
                Self { is_there: most > 0, told: now, left: Duration::ZERO, whole: Duration::ZERO, runs: false }
            }
        }
    }

    fn wait(&self, now: Instant) -> Option<Wait> {
        let until = if self.runs { self.told } else { now } + self.left;
        (until > now).then_some(Wait { until, whole: self.whole })
    }
}

#[derive(Debug, Default)]
pub struct Waits {
    spells: BTreeMap<u16, Wait>,
    groups: BTreeMap<u8, Wait>,
    uses: Option<Wait>,
    passives: BTreeMap<u8, Rest>,
}

impl Waits {
    pub fn hear(&mut self, message: &Message, now: Instant) {
        self.forget_past(now);
        match *message {
            Message::SpellWaits { spell, time } if self.spells.len() < MOST => {
                self.spells.insert(spell, Wait::new(time, now));
            }
            Message::GroupWaits { group, time } => drop(self.groups.insert(group, Wait::new(time, now))),
            Message::Passive(Passive { id, state }) => drop(self.passives.insert(id, Rest::new(state, now))),
            Message::UseWaits(time) => self.uses = Some(Wait::new(time, now)),
            _ => {}
        }
        self.forget_past(now);
    }

    pub fn forget_past(&mut self, now: Instant) {
        self.spells.retain(|_, wait| wait.until > now);
        self.groups.retain(|_, wait| wait.until > now);
        self.uses = self.uses.filter(|wait| wait.until > now);
        for rest in self.passives.values_mut().filter(|rest| rest.wait(now).is_none()) {
            rest.left = Duration::ZERO;
        }
    }

    pub fn count(&self) -> usize {
        let resting = self.passives.values().filter(|rest| !rest.left.is_zero()).count();
        self.spells.len() + self.groups.len() + usize::from(self.uses.is_some()) + resting
    }

    /// How often what is left has to be written again. The passive ones may take hours, or stand still.
    pub fn pace(&self) -> Option<Duration> {
        if !self.spells.is_empty() || !self.groups.is_empty() || self.uses.is_some() {
            return Some(QUICK);
        }
        let runs = self.passives.values().filter(|rest| rest.runs && !rest.left.is_zero());
        runs.map(|rest| if rest.told.elapsed() + SOON < rest.left { SLOW } else { QUICK }).min()
    }

    /// Whether the character has it, and how long until it helps again.
    pub fn passive(&self, id: u8, now: Instant) -> (bool, Option<Wait>) {
        self.passives.get(&id).map_or((false, None), |rest| (rest.is_there, rest.wait(now)))
    }

    /// When the next one is over.
    pub fn next_end(&self, now: Instant) -> Option<Instant> {
        let all = self.spells.values().chain(self.groups.values()).chain(&self.uses);
        all.map(|wait| wait.until).filter(|until| *until > now).min()
    }

    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    pub fn spells(&self) -> impl Iterator<Item = (u16, Wait)> {
        self.spells.iter().map(|(spell, wait)| (*spell, *wait))
    }

    pub fn group(&self, group: SpellGroup) -> Option<Wait> {
        self.groups.get(&(group as u8)).copied()
    }

    /// The longest of the ones that a spell has to wait for.
    pub fn of_spell(&self, spell: &Spell) -> Option<Wait> {
        let own = self.spells.get(&spell.id).copied();
        own.max(self.group(spell.group)).max(self.group(spell.second_group))
    }

    /// The ones of a thing that is used on another. A rune also waits for the spell that it has.
    pub fn of_thing(&self, rune: Option<(&Spell, &Rune)>) -> Option<Wait> {
        let of_rune = rune.and_then(|(spell, rune)| self.spells.get(&spell.id).copied().max(self.group(rune.group)));
        of_rune.max(self.uses)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_one_waits_for_the_longest_and_then_no_more() {
        let now = Instant::now();
        let mut waits = Waits::default();
        waits.hear(&Message::SpellWaits { spell: 80, time: 4000 }, now);
        waits.hear(&Message::GroupWaits { group: 1, time: 2000 }, now);
        waits.hear(&Message::UseWaits(1000), now);
        let after = |time| now + Duration::from_millis(time);
        let group = waits.group(SpellGroup::Attack).unwrap();
        assert_eq!((group.percent(now), group.percent(after(1000)), group.percent(after(1999))), (100, 50, 1));
        assert_eq!((group.text(now), group.text(after(1450))), ("2.0".into(), "0.6".into()));
        assert_eq!(waits.of_thing(None).unwrap().whole, Duration::from_secs(1));
        waits.forget_past(after(2000));
        assert!(waits.group(SpellGroup::Attack).is_none() && waits.of_thing(None).is_none() && !waits.is_empty());
        // Ending at once is as never having begun.
        waits.hear(&Message::SpellWaits { spell: 80, time: 0 }, after(2000));
        assert!(waits.is_empty());
        assert_eq!(Wait::new(125_000, now).text(now), "2:05");
        // What helps by itself may stand still, and there may be none.
        let mut hear = |left, whole, runs| {
            waits.hear(&Message::Passive(Passive { id: 1, state: PassiveState::Wait { left, whole, runs } }), now);
            (waits.passive(1, after(9_000)), waits.count(), waits.pace())
        };
        let left = |(has, wait): (bool, Option<Wait>)| (has, wait.map(|wait| wait.left(after(9_000)).as_secs()));
        let (rest, count, pace) = hear(3_600, 7_200, true);
        assert_eq!((left(rest), count, pace), ((true, Some(3_591)), 1, Some(SLOW)));
        assert_eq!(rest.1.unwrap().percent(after(9_000)), 50);
        let (rest, count, pace) = hear(3_600, 7_200, false);
        assert_eq!((left(rest), count, pace), ((true, Some(3_600)), 1, None));
        let (rest, count, _) = hear(0, 7_200, true);
        assert_eq!((left(rest), count), ((true, None), 0));
        assert!(!hear(0, 0, false).0.0 && !waits.passive(2, now).0);
        // No number of the server is too long.
        waits.hear(&Message::UseWaits(u32::MAX), now);
        assert_eq!(waits.of_thing(None).unwrap().percent(now), 100);
    }
}
