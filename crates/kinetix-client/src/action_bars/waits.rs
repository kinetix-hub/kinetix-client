// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How long until each spell, each kind of spell and the things that are used on others can be used again.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use kinetix_assets::{Rune, Spell, SpellGroup};
use kinetix_protocol::Message;

/// More than there are of spells. The server never tells of so many at once.
const MOST: usize = 512;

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

#[derive(Debug, Default)]
pub struct Waits {
    spells: BTreeMap<u16, Wait>,
    groups: BTreeMap<u8, Wait>,
    uses: Option<Wait>,
}

impl Waits {
    pub fn hear(&mut self, message: &Message, now: Instant) {
        self.forget_past(now);
        match *message {
            Message::SpellWaits { spell, time } if self.spells.len() < MOST => {
                self.spells.insert(spell, Wait::new(time, now));
            }
            Message::GroupWaits { group, time } => drop(self.groups.insert(group, Wait::new(time, now))),
            Message::UseWaits(time) => self.uses = Some(Wait::new(time, now)),
            _ => {}
        }
        self.forget_past(now);
    }

    pub fn forget_past(&mut self, now: Instant) {
        self.spells.retain(|_, wait| wait.until > now);
        self.groups.retain(|_, wait| wait.until > now);
        self.uses = self.uses.filter(|wait| wait.until > now);
    }

    pub fn count(&self) -> usize {
        self.spells.len() + self.groups.len() + usize::from(self.uses.is_some())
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
        // No number of the server is too long.
        waits.hear(&Message::UseWaits(u32::MAX), now);
        assert_eq!(waits.of_thing(None).unwrap().percent(now), 100);
    }
}
