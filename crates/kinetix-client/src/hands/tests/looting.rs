// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The mouse over what a creature left.

use super::*;

const SHIFT: Held = Held { shift: true, ctrl: false, alt: false };
const ALT: Held = Held { shift: false, ctrl: false, alt: true };

/// A corpse with a coin over it, one alone and one under a rat.
fn hunter(preset: &str) -> Player {
    let corpse = || Thing::Item(item(CORPSE, 0));
    let coin = Thing::Item(item(COINS, 5));
    Player::new(preset, vec![vec![coin, corpse()], vec![corpse()], vec![creature(RAT, "Rat"), corpse()]])
}

fn corpse(x: i32, index: u8) -> Target {
    Target { spot: Spot::Tile { at: HOME.moved(x, 0, 0).unwrap(), index }, id: CORPSE }
}

fn looted(x: i32, index: u8) -> Vec<Order> {
    vec![Order::Loot { what: corpse(x, index), with_others: true }]
}

impl Player {
    /// The menu of what is there, with `-` in the place of each line.
    pub(super) fn menu(&mut self, at: Point) -> Vec<String> {
        self.hands.held = Held::default();
        assert_eq!(self.click(Button::Right, at), []);
        let entry = |place: usize| {
            let is_line = self.stage.is_true(&format!("menu.entries.{place}.separator"));
            if is_line { "-".to_owned() } else { self.stage.text(&format!("menu.entries.{place}.text")) }
        };
        (0..20).map(entry).filter(|name| !name.is_empty()).collect()
    }

    /// Presses one entry of the menu.
    pub(super) fn choose(&mut self, at: Point, text: &str) -> Vec<Order> {
        let names: Vec<_> = self.menu(at).into_iter().filter(|name| name != "-").collect();
        let place = names.iter().position(|name| name == text);
        let faces = self.stage.interface.areas("#context-menu .face", names.len());
        let face = faces[place.unwrap_or_else(|| panic!("'{text}' is not in {names:?}"))];
        self.click(Button::Left, Point { x: face.x + 4.0, y: face.y + 4.0 })
    }

    fn click_with(&mut self, held: Held, button: Button, x: u16) -> Vec<Order> {
        self.hands.held = held;
        self.click(button, self.tile(x))
    }
}

#[test]
fn a_corpse_is_looted_with_the_buttons_of_each_way() {
    let mut player = hunter("smart");
    assert_eq!(player.click_with(ALT, Button::Left, 1), looted(1, 2), "also under a coin");
    assert_eq!(player.click_with(ALT, Button::Left, 2), looted(2, 1));
    assert_eq!(player.click_with(ALT, Button::Left, 3), [Order::Attack { creature: RAT, count: 0 }]);
    assert!(matches!(&*player.click_with(Held::default(), Button::Left, 2), [Order::Use { .. }]), "it opens");
    player.stage.change("options.quick-loot", false.into());
    let alone = Order::Loot { what: corpse(2, 1), with_others: false };
    assert_eq!(player.click_with(ALT, Button::Left, 2), [alone]);

    let mut player = hunter("regular");
    assert_eq!(player.click_with(SHIFT, Button::Right, 1), looted(1, 2));
    assert!(matches!(&*player.click_with(SHIFT, Button::Left, 2), [Order::Look(_)]));
    assert!(matches!(&*player.click_with(SHIFT, Button::Right, 3), [Order::Look(_)]), "the rat is there");
}

#[test]
fn the_classic_way_loots_with_the_button_that_was_chosen() {
    let mut player = hunter("classic");
    let none = Held::default();
    assert_eq!(player.click_with(none, Button::Right, 2), looted(2, 1));
    assert!(matches!(&*player.click_with(none, Button::Right, 1), [Order::Use { .. }]), "the coin is what is used");
    assert!(matches!(&*player.click_with(SHIFT, Button::Right, 2), [Order::Use { .. }]), "it can still be opened");
    player.stage.change("options.loot-button", "shift-right".into());
    assert!(matches!(&*player.click_with(none, Button::Right, 2), [Order::Use { .. }]));
    assert_eq!(player.click_with(SHIFT, Button::Right, 2), looted(2, 1));
    player.stage.change("options.loot-button", "left".into());
    assert_eq!(player.click_with(none, Button::Left, 2), looted(2, 1));
    assert_eq!((player.click_with(none, Button::Left, 1), player.hands.walk_to.is_some()), (vec![], true));
}

#[test]
fn the_menu_loots_and_changes_the_list() {
    let mut player = hunter("smart");
    let at = player.tile(2);
    assert_eq!(player.choose(at, "Loot corpse"), looted(2, 1));

    player.fill(0, false, vec![item(SWORD, 0)]);
    let bag = player.inside(0, 0);
    assert_eq!(player.choose(bag, "Add to Loot List"), []);
    assert_eq!(player.hands.to_list.take(), Some(SWORD));
    player.hands.listed.insert(SWORD);
    assert_eq!(player.choose(bag, "Remove from Loot List"), []);
    assert_eq!(player.hands.to_list.take(), Some(SWORD));

    let open = Container { item: item(CORPSE, 0), items: vec![item(SWORD, 0)], capacity: 8, ..Container::default() };
    player.hear(Message::Container(Box::new(open)));
    player.step();
    let sword = Target { spot: Spot::Inside { container: 0, slot: 0 }, id: SWORD };
    assert_eq!(player.choose(bag, "Loot"), [Order::Loot { what: sword, with_others: false }]);
}
