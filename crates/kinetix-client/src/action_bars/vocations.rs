// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The presets that are there from the start, one for each vocation, as in the files of the official client.

use super::board::{Action, Board, How, Slot, Toward};
use super::presets::Preset;

/// By the number of each vocation. The one of a promotion is ten more.
const NAMES: [(u8, &str); 5] = [(1, "Knight"), (2, "Paladin"), (3, "Sorcerer"), (4, "Druid"), (5, "Monk")];

const HEALTH_POTION: u16 = 266;
const MANA_POTION: u16 = 268;
const ROPE: u16 = 3003;
const SHOVEL: u16 = 3457;

/// From the third button on.
fn spells(vocation: u8) -> &'static [&'static str] {
    match vocation % 10 {
        // ASSUMED(15.40): the file that was looked at had other ones here, chosen by who used it. These are the ones that
        // a new character of the others has.
        1 => &["exura infir ico", "exori infir min"],
        2 => &["exura infir", "exori infir con", "exevo infir con"],
        3 => &["exura infir", "exori infir vis", "exevo infir flam hur"],
        4 => &["exura infir", "exori infir tera", "exevo infir frigo hur"],
        5 => &["exura infir", "exori infir pug", "exori infir nia"],
        _ => &[],
    }
}

/// The name of the one for a vocation.
// ASSUMED(15.40): who has none yet begins with the first one. The official client uses the last that was chosen.
pub fn name(vocation: u8) -> &'static str {
    let known = NAMES.iter().find(|(own, _)| *own == vocation % 10);
    known.map_or("Knight", |(_, name)| name)
}

pub fn presets() -> impl Iterator<Item = Preset> {
    NAMES.into_iter().map(|(vocation, _)| preset(vocation))
}

pub fn preset(vocation: u8) -> Preset {
    let mut board = Board::default();
    let objects = [
        (1, HEALTH_POTION, How::Own),
        (2, MANA_POTION, How::Own),
        (11, ROPE, How::Crosshair),
        (12, SHOVEL, How::Crosshair),
    ];
    for (button, id, how) in objects {
        board.put(Slot::new(1, button), Some(Action::Use { id, tier: 0, how }));
    }
    for (button, words) in (3..).zip(spells(vocation)) {
        board.put(Slot::new(1, button), Action::say(words, true, Toward::Ahead));
    }
    Preset { name: name(vocation).to_owned(), buttons: board.buttons, keys: board.keys }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_promotion_changes_nothing_and_no_vocation_has_no_spells() {
        assert_eq!(preset(4), preset(14));
        assert_ne!(preset(4), preset(3));
        let of_nobody = preset(0).buttons;
        assert!(!of_nobody.contains_key(&(1, 3)) && of_nobody.contains_key(&(1, 12)));
        assert_eq!((name(0), name(15), presets().count()), ("Knight", "Monk", 5));
    }
}
