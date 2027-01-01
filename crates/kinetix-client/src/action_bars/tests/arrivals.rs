// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What gets to the buttons by other ways: carried from the list of spells, learned, worn, or helping by itself.

use kinetix_protocol::{Monk, Passive, PassiveState, Player, Standing};

use super::*;

const RING: u16 = 100;
const WORN_RING: u16 = 101;

fn action(client: &Client, place: &str) -> Option<Action> {
    client.bars.board.action(slot(place)).cloned()
}

fn at_level(level: u16) -> Message {
    Message::Player(Player { level, mana: 100, most_mana: 100, ..Player::default() })
}

/// Two rings: the second one is what the first one becomes when it is worn.
fn rings() -> Appearances {
    let object = |id: u16, flags: &[u8]| {
        let picture = [0x12, 4, 0x1A, 2, 40, 1];
        let inside = [&[8, id as u8][..], &picture, &[0x1A, flags.len() as u8], flags].concat();
        [vec![0x0A, inside.len() as u8], inside].concat()
    };
    // Something that is worn, and `changedtoexpire`, with the object that it was before.
    let was = [0x90, 0x02, 1, 0xCA, 0x02, 2, 8, RING as u8];
    Appearances::read(&[object(RING, &was[..3]), object(WORN_RING, &was)].concat()).unwrap()
}

#[test]
fn a_spell_is_carried_from_the_list_to_a_button() {
    let mut client = Client::new();
    client.bars.clear(1, &client.layouts);
    let row = Value::map([("number", 88_u32.into()), ("name", "Energy Strike".into()), ("icon", 28_u32.into())]);
    client.stage.change("spell-list", Value::map([("rows", Value::List(vec![row]))]));
    client.stage.open_window("spell-list");
    client.step();
    let area = client.stage.interface.area("#spell-list .picture").unwrap();
    let from = Point { x: area.x + 16.0, y: area.y + 16.0 };
    let carry = |client: &mut Client, to: &str| {
        client.go(from);
        client.down(Mouse::Left);
        client.go(client.at(to));
        client.step();
        let icon = client.stage.value("actions.carried.0.action.icon");
        client.up(Mouse::Left);
        assert_eq!(client.stage.value("actions.carried"), Value::Nil);
        icon
    };
    assert_eq!(carry(&mut client, "1.2"), 28_u32.into());
    assert_eq!(action(&client, "1.2"), say("exori vis", Toward::Ahead));
    // A locked bar receives nothing, and a click is not carrying.
    client.stage.change("actions.bottom.locked", true.into());
    client.step();
    carry(&mut client, "1.3");
    assert_eq!(action(&client, "1.3"), None);
    client.click(Mouse::Left, from);
    assert!(client.bars.grabbed.is_none());
}

#[test]
fn a_spell_that_was_learned_goes_to_the_first_free_button() {
    let mut client = Client::new();
    client.bars.clear(1, &client.layouts);
    client.put("1.1", say("exiva \"", Toward::Ahead));
    client.hear(at_level(8));
    client.hear(Message::Spells(vec![1]));
    client.step();
    assert_eq!(action(&client, "1.2"), None, "it already had this one when it came");
    // Learned, but its level is higher.
    client.hear(Message::Spells(vec![1, 20, 88]));
    client.step();
    assert_eq!((action(&client, "1.2"), action(&client, "1.3")), (None, None), "one is there and the other cannot be");
    client.hear(at_level(12));
    client.step();
    client.step();
    assert_eq!(action(&client, "1.2"), say("exori vis", Toward::Ahead));
    assert_eq!(client.face("1.2", "news"), true.into());
    client.go(client.at("1.2"));
    client.step();
    assert_eq!(client.face("1.2", "news"), Value::Nil);
    // The player may not want it.
    client.stage.change("options.buttons.inserts", false.into());
    client.step();
    client.hear(Message::Spells(vec![1, 20, 88, 90]));
    client.step();
    assert_eq!(action(&client, "1.3"), None);
}

#[test]
fn the_smart_mode_finds_what_the_ring_became() {
    let mut client = Client::new();
    client.files = rings();
    let ring = |how| Some(Action::Use { id: RING, tier: 0, how });
    client.put("1.1", ring(How::Equip));
    client.put("1.2", ring(How::Smart));
    let press = |client: &mut Client, code| client.press(code, NONE).1;
    let equip = |id| [Order::Equip { id, tier: None }];
    assert_eq!(press(&mut client, KeyCode::F2), equip(RING));
    client.hear(Message::Worn { slot: 9, item: Some(Item { id: WORN_RING, ..Item::default() }) });
    client.bars.is_stale = true;
    client.step();
    assert_eq!(press(&mut client, KeyCode::F1), equip(RING));
    assert_eq!(press(&mut client, KeyCode::F2), equip(WORN_RING));
    assert_eq!((client.face("1.1", "look"), client.face("1.2", "look")), ("full".into(), "worn".into()));

    // The window only offers it for what changes, and for putting it on.
    client.choose("1.2", "Edit Object");
    let is_there = |client: &Client| client.stage.interface.area("#smart").is_some();
    assert!(is_there(&client) && client.stage.is_true("assign.smart"));
    client.act("#ok");
    assert_eq!(action(&client, "1.2"), ring(How::Smart));
    client.put("1.3", Some(Action::Use { id: WORN_RING, tier: 0, how: How::Equip }));
    client.choose("1.3", "Edit Object");
    assert!(!is_there(&client));
}

#[test]
fn a_passive_only_shows_when_it_helps_again() {
    let mut client = Client::new();
    client.choose("1.1", "Assign Passive Ability");
    assert!(client.stage.interface.is_open("assign-passive"));
    assert!(client.stage.interface.texts().any(|text| text == "No passive ability selected"));
    client.act(".passive");
    client.act("#ok");
    assert_eq!(action(&client, "1.1"), Some(Action::Passive(1)));
    assert_eq!((client.face("1.1", "passive"), client.face("1.1", "dim")), (0_u32.into(), true.into()));
    let state = PassiveState::Wait { left: 3_600, whole: 7_200, runs: true };
    client.hear(Message::Passive(Passive { id: 1, state }));
    client.step();
    assert_eq!(client.face("1.1", "dim"), false.into());
    assert!(client.face("1.1", "wait") != Value::Nil && client.face("1.1", "left") != Value::Nil);
    assert_eq!(client.press(KeyCode::F1, NONE).1, [], "it cannot be used");
}

#[test]
fn the_virtue_that_a_monk_follows_has_a_border() {
    let mut client = Client::new();
    client.hear(Message::Standing(Standing { has_premium: true, vocation: 5, has_shield: false, has_prey: true }));
    client.step();
    client.put("1.1", say("exura", Toward::Ahead));
    client.hear(Message::Monk(Monk::Virtue(Some(1))));
    client.step();
    assert_eq!(client.face("1.1", "active"), true.into());
    client.hear(Message::Monk(Monk::Virtue(None)));
    client.step();
    assert_eq!(client.face("1.1", "active"), Value::Nil);
}
