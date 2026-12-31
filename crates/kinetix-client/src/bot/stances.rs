// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which stances are on. The server only tells it of the virtues; of the others it says a sentence when they change.

use kinetix_assets::{Spell, Spells};
use kinetix_protocol::{Message, Monk};

/// There is one stance and one aura at a time.
#[derive(Debug, Clone, Default)]
pub struct Stances(Vec<u16>);

impl Stances {
    // ASSUMED(15.40): "Protector activated." and "Protector deactivated.", as our server says. One that was already on
    // when the character entered is not known, so it is turned off once and then on again.
    pub fn hear(&mut self, message: &Message, spells: &Spells) {
        match message {
            Message::Monk(Monk::Virtue(virtue)) => self.0 = virtue.iter().copied().collect(),
            Message::Text { text, .. } => {
                let Some((name, change)) = text.strip_suffix('.').and_then(|text| text.rsplit_once(' ')) else {
                    return;
                };
                let is_on = match change {
                    "activated" => true,
                    "deactivated" => false,
                    _ => return,
                };
                let Some(spell) = spells.iter().find(|spell| spell.name == name) else { return };
                let is_other = |id: &u16| spells.get(*id).is_some_and(|other| other.second_group != spell.second_group);
                self.0.retain(is_other);
                self.0.extend(is_on.then_some(spell.id));
            }
            _ => {}
        }
    }

    pub fn has(&self, spell: &Spell) -> bool {
        self.0.contains(&spell.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stance_is_known_by_what_the_server_says() {
        let spells = Spells::read(include_str!("../../../../tests/samples/spells.json")).unwrap();
        let mut stances = Stances::default();
        let mut hear = |text: &str| {
            stances.hear(&Message::Text { mode: 22, channel: None, text: text.into() }, &spells);
            [132, 133, 311].map(|id| stances.has(spells.get(id).unwrap()))
        };
        assert_eq!(hear("Protector activated."), [true, false, false]);
        assert_eq!(hear("Aura of Sapped Strength activated."), [true, false, true]);
        assert_eq!(hear("Blood Rage activated."), [false, true, true]);
        assert_eq!(hear("Shared Experience has been deactivated."), [false, true, true]);
        assert_eq!(hear("Blood Rage deactivated."), [false, false, true]);
        stances.hear(&Message::Monk(Monk::Virtue(Some(274))), &spells);
        assert!(stances.has(spells.get(274).unwrap()));
    }
}
