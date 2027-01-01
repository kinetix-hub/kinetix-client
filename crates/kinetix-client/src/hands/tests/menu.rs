// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the menu offers for things and for creatures.

use super::*;

#[test]
fn the_menu_has_the_entries_of_the_official_client() {
    let mut player =
        Player::new("smart", [vec![vec![thing(BAG, 0)]], vec![vec![]; 5], vec![vec![creature(RAT, "Rat")]]].concat());
    // Far enough for the menu not to be over it.
    let (bag, rat) = (player.tile(1), player.tile(7));
    player.click(Button::Right, bag);
    let entries = player.entries();
    for entry in ["Look", "(Shift)", "Open", "(Ctrl)"] {
        assert!(entries.iter().any(|text| text == entry), "{entry}: {entries:?}");
    }
    // A press outside only closes it.
    assert_eq!(player.click(Button::Left, rat), []);
    assert!(!player.stage.interface.is_open("context-menu"));
    player.click(Button::Right, rat);
    assert!(player.entries().iter().any(|text| text == "Copy Name"));
    let look = player.middle("#context-menu .face");
    assert_eq!(player.click(Button::Left, look), [Order::Look(on(7, 1, CREATURE))]);
}

#[test]
fn a_tab_to_talk_with_a_player_opens_from_the_menu() {
    let Thing::Creature(mut bento) = creature(RAT, "Bento") else { unreachable!() };
    bento.kind = Kind::Player(1);
    let mut player = Player::new("smart", [vec![vec![]; 6], vec![vec![Thing::Creature(bento)]]].concat());
    let bento = player.tile(7);
    player.click(Button::Right, bento);
    let entries = player.entries();
    assert!(entries.iter().any(|text| text == "Message to Bento"), "{entries:?}");
    let menu = player.stage.interface.area("#context-menu").unwrap();
    // Down the menu, until the one that opens it.
    for down in (4..menu.height as u32).step_by(8) {
        let at = Point { x: menu.x + 20.0, y: menu.y + down as f32 };
        player.click(Button::Right, bento);
        player.click(Button::Left, at);
        if player.hands.spoken_to.is_some() {
            break;
        }
    }
    assert_eq!(player.hands.spoken_to.as_deref(), Some("Bento"));
}

#[test]
fn the_menu_says_who_may_look_closely_at_whom() {
    use kinetix_protocol::{Closeness, InspectRequest};

    let Thing::Creature(mut bento) = creature(RAT, "Bento") else { unreachable!() };
    bento.kind = Kind::Player(1);
    let mut player = Player::new("smart", [vec![vec![]; 6], vec![vec![Thing::Creature(bento)]]].concat());
    let at = player.tile(7);
    let mut offered = |is_asked, may_look, is_allowed| {
        let closeness = Closeness { is_asked, may_look, is_allowed };
        player.hear(Message::Closeness { player: RAT, closeness });
        player.click(Button::Right, at);
        let entries = player.entries();
        player.stage.close("context-menu");
        entries.into_iter().filter(|text| text.to_lowercase().contains("inspect")).collect::<Vec<_>>()
    };
    assert_eq!(offered(false, false, false), ["Ask to inspect Bento", "Invite Bento to inspect me"]);
    assert_eq!(offered(true, true, false), ["Inspect Bento", "Allow Bento to inspect me"]);
    assert_eq!(offered(true, false, true), ["Ask to inspect Bento", "Revoke Bento's allowance to inspect me"]);
    player.stage.choices.keys.lets_everyone_inspect = true;
    let choices = entries::inspect_choices(&player.state, RAT, true);
    assert_eq!(choices, [("ask-to-inspect", Order::Inspect(InspectRequest::Ask(RAT)))]);
    // Nobody does it to itself.
    assert_eq!(entries::inspect_choices(&player.state, OWN, false), []);
    // Only the player changes what it wears.
    assert_eq!(entries::look_choices(&player.state, RAT), []);
    let names = |state| entries::look_choices(state, OWN).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    assert_eq!(names(&player.state), ["customise", "mount"]);
}

#[test]
fn what_can_be_taken_is_looked_at_closely() {
    let mut player = Player::new("smart", vec![vec![thing(SWORD, 0)], vec![thing(LEVER, 0)]]);
    let (sword, lever) = (player.tile(1), player.tile(2));
    player.click(Button::Right, lever);
    assert!(!player.entries().iter().any(|text| text == "Inspect"));
    player.stage.close("context-menu");
    player.click(Button::Right, sword);
    assert_eq!(player.entries().iter().filter(|text| *text == "Inspect").count(), 1);
    let menu = player.stage.interface.area("#context-menu").unwrap();
    let asked = (4..menu.height as u32).step_by(8).find_map(|down| {
        player.stage.close("context-menu");
        player.click(Button::Right, sword);
        let at = Point { x: menu.x + 20.0, y: menu.y + down as f32 };
        let orders = player.click(Button::Left, at);
        orders.into_iter().find(|order| matches!(order, Order::LookCloserAt(_)))
    });
    assert_eq!(asked, Some(Order::LookCloserAt(on(1, 1, SWORD).spot)));
}
