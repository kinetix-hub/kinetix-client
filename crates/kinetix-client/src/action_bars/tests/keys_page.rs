// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The pages with the keys, in the real window of the options, and the presets.

use super::*;
use crate::settings::Kept;

const CTRL: Keys = Keys { ctrl: true, ..NONE };

impl Client {
    fn open_page(&mut self, page: &str) {
        self.stage.change("options.page", page.into());
        self.stage.open_window("options");
        self.step();
        self.step();
    }

    fn rows(&self) -> Vec<String> {
        let id = |row| self.stage.text(&format!("hotkeys.rows.{row}.id"));
        (0..500).map(id).take_while(|id| !id.is_empty()).collect()
    }

    /// A part of the row of something: "text", "first" or "second".
    fn row(&self, id: &str, part: &str) -> String {
        let row = self.rows().iter().position(|own| own == id).unwrap_or_else(|| panic!("{id}"));
        self.stage.text(&format!("hotkeys.rows.{row}.{part}"))
    }

    /// Gives a key by the windows.
    fn give(&mut self, id: &str, edit: &str, code: KeyCode, held: Keys) {
        // Only a row that is seen is pressed.
        self.stage.change("hotkeys.search", self.row(id, "text").into());
        self.stage.change("hotkeys.chosen", id.into());
        self.step();
        self.step();
        self.act(edit);
        self.stage.change("hotkeys.search", "".into());
        assert!(self.stage.interface.is_open("edit-hotkey"), "{id} {edit}");
        self.press(code, held);
    }

    fn name(&mut self, button: &str, name: &str) {
        self.act(button);
        self.stage.change("hotkeys.naming.text", name.into());
        self.step();
        self.act("#preset-name #ok");
    }

    fn heard(&mut self, code: KeyCode, held: Keys) -> Heard {
        let room = self.stage.map_place();
        let reach = Reach { view: &Flat, state: &self.state, files: &self.files, fight: &self.fight, room };
        let press = Press { code, held, is_new: true };
        self.bars.key(press, &reach, &mut self.hands, &mut self.stage, &self.layouts)
    }
}

#[test]
fn a_key_of_the_client_is_changed_and_cancelled() {
    let mut client = Client::new();
    client.open_page("hotkeys");
    assert_eq!(client.rows().len(), Deed::all().count());
    assert_eq!((client.row("stop", "first"), client.row("stop", "group")), ("Esc".into(), "Movement:".into()));
    assert_eq!(client.row("attack-next", "first"), "", "the window begins with the way that the chat is in");
    client.give("stop", ".edit-second", KeyCode::F1, NONE);
    assert!(client.stage.text("assign.warning").contains("overwritten") && client.stage.is_true("assign.ready"));
    client.act("#edit-hotkey #ok");
    assert_eq!((client.row("stop", "first"), client.row("stop", "second")), ("Esc".into(), "F1".into()));
    assert_eq!(client.heard(KeyCode::F1, NONE), Heard::Deed(Deed::Stop));

    client.act("#cancel");
    assert!(!client.stage.interface.is_open("options"));
    assert_ne!(client.heard(KeyCode::F1, NONE), Heard::Deed(Deed::Stop));
    client.open_page("hotkeys");
    client.give("stop", ".edit-first", KeyCode::Pause, NONE);
    client.act("#edit-hotkey #ok");
    client.act("#options #ok");
    client.open_page("hotkeys");
    client.act("#cancel");
    assert_eq!(client.heard(KeyCode::Pause, NONE), Heard::Deed(Deed::Stop), "what was accepted stays");
    client.open_page("hotkeys");
    client.act("#reset");
    assert_eq!(client.row("stop", "first"), "Esc");
}

#[test]
fn each_way_of_the_chat_has_its_own_keys() {
    let mut client = Client::new();
    client.open_page("hotkeys");
    client.stage.change("hotkeys.mode", "chat-off".into());
    client.step();
    assert_eq!((client.row("go-north", "first"), client.row("chat-once", "second")), ("W".into(), "Num+Enter".into()));
    client.give("go-north", ".edit-second", KeyCode::KeyI, CTRL);
    assert!(!client.stage.is_true("assign.ready") && !client.stage.text("assign.warning").is_empty());
    client.press(KeyCode::KeyI, NONE);
    client.act("#edit-hotkey #ok");
    client.act("#options #ok");
    assert_eq!(client.heard(KeyCode::KeyI, NONE), Heard::Nothing, "with the chat on it is a letter");
    client.stage.change("chat-input.mode", "off".into());
    assert_eq!(client.heard(KeyCode::KeyI, NONE), Heard::Deed(Deed::Go(kinetix_core::Way::North)));
}

#[test]
fn an_action_can_have_only_a_key() {
    let mut client = Client::new();
    client.open_page("custom-hotkeys");
    assert_eq!(client.rows(), [""; 0]);
    client.stage.change("hotkeys.search", "".into());
    client.obey(kinetix_script::GameCommand::Hotkeys(kinetix_script::HotkeyStep::NewText));
    client.stage.change("assign.text", "hello there".into());
    client.step();
    client.act("#assign-text #ok");
    assert_eq!((client.rows(), client.stage.text("hotkeys.chosen")), (vec!["0.1".into()], "0.1".into()));
    client.act(".edit-first");
    client.press(KeyCode::Digit1, CTRL);
    client.act("#edit-hotkey #ok");
    client.act("#apply");
    assert_eq!(client.bars.said, [""; 0], "it was only chosen");
    client.act("#options #ok");
    client.press(KeyCode::Digit1, CTRL);
    assert_eq!(client.bars.said.last().map(String::as_str), Some("hello there"));

    client.open_page("custom-hotkeys");
    client.stage.change("hotkeys.chosen", "0.1".into());
    client.step();
    client.step();
    client.act(".edit-first");
    client.act("#edit-hotkey #clear");
    assert_eq!(client.rows(), ["0.1"]);
    client.act("#options #ok");
    assert_eq!(client.bars.board.button(slot("0.1")), None, "without a key it is nothing");
}

#[test]
fn the_buttons_are_listed_with_what_they_do() {
    let mut client = Client::new();
    client.put("9.50", say("far away", Toward::Ahead));
    client.open_page("button-hotkeys");
    let rows = client.rows();
    // The four bars that are seen, and the only button of another.
    assert_eq!((rows.len(), rows.last().map(String::as_str)), (201, Some("9.50")));
    assert_eq!((client.row("1.1", "first"), client.row("9.50", "group")), ("F1".into(), "Action Button 9.50:".into()));
    client.stage.change("hotkeys.search", "FAR".into());
    client.step();
    assert_eq!(client.rows(), ["9.50"]);
    client.stage.change("options.page", "controls".into());
    client.step();
    assert_eq!(client.rows(), [""; 0], "a page that is not seen has none");
}

#[test]
fn presets_are_made_named_and_removed() {
    let mut client = Client::new();
    client.open_page("hotkeys");
    let presets = |client: &Client| client.bars.presets.names().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(client.stage.text("hotkeys.preset"), "Knight");
    client.name("#copy-preset", "druid");
    assert!(client.stage.interface.is_open("preset-name") && client.stage.is_true("hotkeys.naming.wrong"));
    client.stage.change("hotkeys.naming.text", "Hunt".into());
    client.step();
    client.act("#preset-name #ok");
    assert!(!client.stage.interface.is_open("preset-name"));
    assert_eq!((presets(&client).len(), client.stage.text("hotkeys.preset")), (6, "Hunt".into()));
    client.name("#rename-preset", "War");
    client.act("#remove-preset");
    client.act("#remove-preset #yes");
    assert!(!presets(&client).contains(&"War".into()) && presets(&client).len() == 5);
    client.stage.change("hotkeys.preset", "Druid".into());
    client.step();
    assert_eq!(client.bars.preset, "Druid");
    client.act("#cancel");
    assert_eq!(client.bars.preset, "Knight");

    let told = client.bars.choose_beside(true, &client.stage, &client.layouts);
    assert_eq!((told.as_deref(), client.bars.preset.as_str()), (Some("Switched to hotkey preset 'Monk'."), "Monk"));
}

#[test]
fn a_bar_is_shown_and_hidden_by_a_key() {
    let mut client = Client::new();
    let bars = |client: &Client| client.bars.board.bars(Side::Bottom);
    client.bars.toggle_bar(3, &mut client.stage, &client.layouts);
    assert_eq!(bars(&client), [1, 2, 3]);
    client.bars.toggle_side(0, &mut client.stage, &client.layouts);
    client.step();
    assert_eq!((bars(&client), client.stage.is_true("options.action-bars.0.all")), (vec![], false));
    client.bars.toggle_bar(1, &mut client.stage, &client.layouts);
    client.step();
    assert_eq!(bars(&client), [1, 2, 3], "a bar of a side that was away comes with it");
}

#[test]
fn a_character_has_its_preset_and_the_buttons_from_before_become_one() {
    let folder = std::env::temp_dir().join(format!("kinetix-own-presets-{}", std::process::id()));
    let mut client = Client::new();
    let mut enter = |character: &str, change: &dyn Fn(&mut Client)| {
        client.bars.close(&mut client.stage);
        client.layouts = Layouts::new(Some(Kept::open(Some(folder.clone()))));
        client.layouts.enter(character, &mut client.stage);
        change(&mut client);
        client.bars.open(&mut client.stage, &client.layouts);
        client.step();
        (client.bars.preset.clone(), client.bars.board.action(slot("2.2")).cloned())
    };
    let old = toml::from_str::<toml::Value>(
        "shown = [1, 5]\nbuttons = { \"2.2\" = { say = \"hi\" } }\nkeys = { chat-on = { F9 = \"2.2\" } }",
    );
    let hi = say("hi", Toward::Ahead);
    let old = old.unwrap();
    let received = enter("Ana Lua", &|client| client.layouts.keep(PART, Some(old.clone())));
    assert_eq!(received, ("Ana Lua".into(), hi.clone()));
    assert_eq!(enter("Bia", &|_| {}), ("Knight".into(), None));
    let chosen = enter("Bia", &|client| {
        let kept = toml::from_str::<toml::Value>("preset = \"Monk\"").unwrap();
        client.layouts.keep(PART, Some(kept));
    });
    assert_eq!(chosen.0, "Monk");
    // The one with the name of the character comes first, unless the player does not want it.
    let of_name = |client: &mut Client| {
        let kept = toml::from_str::<toml::Value>("preset = \"Monk\"").unwrap();
        client.layouts.keep(PART, Some(kept));
    };
    assert_eq!(enter("Ana Lua", &of_name), ("Ana Lua".into(), hi));
    let without = enter("Ana Lua", &|client| client.stage.change("options.auto-preset", false.into()));
    assert_eq!(without.0, "Monk");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
#[ignore = "a measurement: cargo test --release -p kinetix-client -- --ignored --nocapture the_longest_table"]
fn the_longest_table() {
    let mut client = Client::new();
    for bar in 1..=9 {
        client.bars.board.shown.insert(bar);
    }
    for page in ["hotkeys", "button-hotkeys"] {
        let start = Instant::now();
        client.open_page(page);
        let opened = start.elapsed();
        let start = Instant::now();
        client.stage.change("hotkeys.chosen", "1.5".into());
        client.step();
        println!("{page}: {} rows, opened in {opened:?}, chosen in {:?}", client.rows().len(), start.elapsed());
        client.stage.close("options");
        client.step();
    }
}
