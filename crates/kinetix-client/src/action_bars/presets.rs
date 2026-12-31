// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the bars have for a character that never changed them, as in the files of the official client.

use super::board::{Action, Board, How, Slot, Toward};

const HEALTH_POTION: u16 = 266;
const MANA_POTION: u16 = 268;
const ROPE: u16 = 3003;
const SHOVEL: u16 = 3457;

/// From the third button on, by the number of the vocation. The one of a promotion is ten more.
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

pub fn board(vocation: u8) -> Board {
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
    board
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_promotion_changes_nothing_and_no_vocation_has_no_spells() {
        assert_eq!(board(4), board(14));
        assert_ne!(board(4), board(3));
        assert!(board(0).action(Slot::new(1, 3)).is_none() && board(0).action(Slot::new(1, 12)).is_some());
    }
}
