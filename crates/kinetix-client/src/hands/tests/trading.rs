// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Something offered to another player.

use super::*;

const BENTO: u32 = 12;

impl Player {
    fn open_menu(&mut self, at: Point) {
        if !self.stage.interface.is_open("context-menu") {
            self.click(Button::Right, at);
        }
    }

    /// Opens the menu of what is at this tile and presses its entry to trade.
    fn offer(&mut self, x: u16) -> bool {
        let at = self.tile(x);
        self.open_menu(at);
        let has_it = self.entries().iter().any(|text| text == "Trade with ...");
        let menu = self.stage.interface.area("#context-menu").unwrap();
        for down in (4..menu.height as u32).step_by(8) {
            self.open_menu(at);
            self.click(Button::Left, Point { x: menu.x + 20.0, y: menu.y + down as f32 });
            if matches!(self.hands.aimed, Some(Aimed::Trade(_))) {
                return has_it;
            }
            self.hands.let_go(&mut self.stage);
        }
        self.stage.close("context-menu");
        assert!(!has_it, "the entry does nothing");
        false
    }
}

#[test]
fn a_thing_is_offered_to_the_player_that_is_pointed_at() {
    let Thing::Creature(mut bento) = creature(BENTO, "Bento") else { unreachable!() };
    bento.kind = Kind::Player(1);
    let tiles = vec![vec![thing(SWORD, 0)], vec![thing(WALL, 0)], vec![Thing::Creature(bento)]];
    let mut player = Player::new("smart", [tiles, vec![vec![creature(RAT, "Rat")]]].concat());
    assert!(!player.offer(2), "a wall is not given");
    assert!(player.offer(1));
    let bento = player.tile(3);
    assert_eq!(player.click(Button::Left, bento), [Order::OfferTrade { what: on(1, 1, SWORD), to: BENTO }]);
    assert!(player.offer(1));
    let rat = player.tile(4);
    assert_eq!(player.click(Button::Left, rat), []);
    assert_eq!(player.hands.refusal, Some("Select a player to trade with."));
}
