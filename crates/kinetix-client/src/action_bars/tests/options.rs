// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the options change in the bars.

use super::*;

#[test]
fn the_options_say_which_bars_are_seen_and_how_the_buttons_look() {
    let mut client = Client::new();
    let is_seen = |client: &Client, bar: u8| client.bars.board.bars(Side::of(bar)).contains(&bar);
    client.put("1.1", say("exura", Toward::Ahead));
    client.hear(Message::SpellWaits { spell: 1, time: 10_000 });
    client.step();
    assert!(is_seen(&client, 1) && !is_seen(&client, 3));
    assert_eq!(client.stage.value("options.action-bars.0.bars.2.shown"), Value::Bool(false));

    client.stage.change("options.action-bars.0.bars.2.shown", true.into());
    client.step();
    assert!(is_seen(&client, 3));
    client.stage.change("options.action-bars.0.all", false.into());
    client.step();
    assert!(!is_seen(&client, 1) && client.bars.board.shown.contains(&3), "the choice of each one stays");
    client.stage.change("options.action-bars.0.all", true.into());
    client.step();

    client.step();
    assert!(client.face("1.1", "hint") != Value::Nil && client.face("1.1", "wait") != Value::Nil);
    for part in ["hint", "wait", "seconds"] {
        client.stage.change(&format!("options.buttons.{part}"), false.into());
    }
    client.step();
    client.step();
    assert_eq!(["hint", "wait", "left"].map(|part| client.face("1.1", part)), [Value::Nil, Value::Nil, Value::Nil]);
    assert!(client.stage.value("cooldowns.spells.0") != Value::Nil);
    client.stage.change("options.waiting-bar", false.into());
    client.step();
    client.step();
    assert_eq!(client.bars.wake_at(), None, "what is not seen is not counted");

    client.bars.clear(1, &client.layouts);
    client.step();
    assert_eq!(client.face("1.1", "look"), Value::Text("empty".into()));
}

#[test]
fn a_bar_is_marked_to_be_cleared_by_its_button() {
    let mut client = Client::new();
    client.put("1.1", say("exura", Toward::Ahead));
    client.stage.change("options.advanced", true.into());
    client.stage.change("options.page", "action-bars".into());
    client.stage.open_window("options");
    client.step();
    client.step();
    let button = client.stage.interface.area(".clear button").unwrap();
    assert_eq!((button.width, button.height), (43.0, 20.0));
    client.click(Mouse::Left, Point { x: button.x + 20.0, y: button.y + 10.0 });
    client.step();
    assert!(client.stage.is_true("options.action-bars.0.bars.0.clear"));
    assert!(client.face("1.1", "look") != Value::Text("empty".into()), "only with Ok or Apply");
}
