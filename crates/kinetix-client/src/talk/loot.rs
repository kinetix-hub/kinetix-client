// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a creature left, as it is read: each item with the color of what it is worth, when the player wants it.

use std::cell::Cell;

use kinetix_state::texts;

use crate::options::LootColor;
use crate::stage::Stage;

impl Stage {
    /// The text without the numbers of its items, and whether it says colors.
    pub fn loot_text(&self, told: &str) -> (String, bool) {
        if self.choices.loot_color == LootColor::None {
            return (texts::without_codes(told), false);
        }
        // ASSUMED(15.40): a text that names no item, as the one of an empty creature, keeps the color it always has.
        let has_items = Cell::new(false);
        let colored = |item: u16, name: &str| {
            has_items.set(true);
            match self.prices.color(item) {
                Some(color) => format!("{{{color}|{name}}}"),
                None => name.to_owned(),
            }
        };
        (texts::with_items(told, colored), has_items.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_text_that_names_items_has_their_colors() {
        let given = ["--root", concat!(env!("CARGO_MANIFEST_DIR"), "/../..")].map(str::to_owned);
        let mut stage = Stage::open(&crate::arguments::Arguments::read(given.into_iter()).unwrap()).unwrap();
        let told = "Loot of a rat: {3031|2 gold coins}.";
        assert_eq!(stage.loot_text(told), ("Loot of a rat: 2 gold coins.".to_owned(), false));
        stage.choices.loot_color = LootColor::Frames;
        assert!(stage.loot_text(told).1);
        for plain in ["Loot of a rat: 2 gold coins.", "You see a rat.", "Loot of a rat: nothing."] {
            assert_eq!(stage.loot_text(plain), (plain.to_owned(), false));
        }
    }
}
