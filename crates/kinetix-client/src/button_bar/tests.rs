// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bar of buttons and its page in the options, with the real files and without a window.

use kinetix_script::Command;

use super::*;
use crate::arguments::Arguments;
use crate::hotkeys::Deed;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const SHOWN: &str = "options.button-bar.shown";
const HIDDEN: &str = "options.button-bar.hidden";

struct Client {
    stage: Stage,
    battle: Battle,
    bar: ButtonBar,
    layouts: Layouts,
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        let layouts = Layouts::default();
        let mut battle = Battle::default();
        battle.open(&mut stage, &layouts);
        let mut bar = ButtonBar::default();
        bar.open(&mut stage, &layouts);
        let mut client = Self { stage, battle, bar, layouts };
        client.update();
        client
    }

    fn update(&mut self) {
        self.bar.update(&self.battle, &mut self.stage, &self.layouts);
        self.stage.update();
    }

    fn click(&mut self, selector: &str) {
        self.stage.click(selector).unwrap_or_else(|| panic!("nothing matches '{selector}'"));
        self.stage.update();
        self.update();
    }

    fn asked(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.stage.requests)
    }

    fn is_pressed(&self, name: &str) -> bool {
        let Value::List(buttons) = self.stage.value("button-bar.buttons") else { panic!("no buttons") };
        let is = |button: &&Value| button.get("name") == Some(&name.into());
        buttons.iter().find(is).unwrap().get("is-open").unwrap().is_true()
    }
}

#[test]
fn each_button_does_what_a_key_does() {
    let mut client = Client::new();
    client.stage.change("guild.is-on", false.into());
    client.update();
    assert!(client.stage.click("#button-bar .guild").is_none(), "only where there are guilds");
    client.stage.change("guild.is-on", true.into());
    client.update();
    let buttons = names(&client.stage.value(SHOWN));
    assert_eq!(buttons.len(), 24);
    for button in &buttons {
        client.asked();
        client.click(&format!("#button-bar .{button}"));
        if button == "manage" {
            assert!(client.asked().is_empty() && client.stage.interface.is_open("options"));
            assert_eq!(client.stage.text("options.page"), "buttons");
            client.stage.close("options");
            client.update();
        } else {
            assert!(Deed::named(button).is_some(), "{button}");
            assert_eq!(client.asked(), [Command::Act(button.clone())]);
        }
    }
    for button in ["options", "leave"] {
        client.click(&format!("#button-bar .{button}"));
        assert!(Deed::named(button).is_some());
        assert_eq!(client.asked(), [Command::Act(button.into())]);
    }
}

#[test]
fn a_button_is_pressed_while_its_window_is_open() {
    let mut client = Client::new();
    assert!(!client.is_pressed("skills"));
    client.stage.open_window("skills");
    client.update();
    assert!(client.is_pressed("skills") && !client.is_pressed("spell-list"));
    client.stage.close("skills");
    client.update();
    assert!(!client.is_pressed("skills"));
}

#[test]
fn the_buttons_can_be_put_out_of_sight() {
    let mut client = Client::new();
    client.click("#button-bar .fold");
    assert!(client.stage.click("#button-bar .skills").is_none());
    assert!(!client.bar.is_open);
    client.click("#button-bar .fold");
    client.click("#button-bar .skills");
}

#[test]
fn the_player_chooses_the_buttons_and_their_order() {
    let mut client = Client::new();
    client.stage.change("options.advanced", true.into());
    client.stage.change("options.page", "buttons".into());
    client.stage.open_window("options");
    client.update();

    client.click("#shown-buttons table-row");
    assert_eq!(client.stage.text("options.button-bar.chosen"), "skills");
    client.click("#button-up");
    client.click("#button-down");
    assert_eq!(names(&client.stage.value(SHOWN))[..3], ["battle", "skills", "spell-list"]);

    client.click("#hide-button");
    assert_eq!(names(&client.stage.value(HIDDEN)), ["skills"]);
    assert!(client.stage.click("#button-bar .skills").is_none());
    client.click("#hidden-buttons table-row");
    client.click("#show-button");
    assert_eq!(names(&client.stage.value(SHOWN)).last().unwrap(), "skills");
    assert_eq!(client.stage.value(HIDDEN), Value::List(Vec::new()));

    client.click("#cancel");
    assert_eq!(names(&client.stage.value(SHOWN))[0], "skills");
}

#[test]
fn every_button_is_in_one_list_whatever_the_file_says() {
    let list = |names: &[&str]| Value::List(names.iter().map(|name| (*name).into()).collect());
    let lists = |shown, hidden| Value::map([(OPTION, Value::map([("shown", shown), ("hidden", hidden)]))]);
    let first = lists(list(&["a", "b", "c", "d"]), list(&["e"]));
    let mut options = lists(list(&["c", "x", "c", "a"]), list(&["a", "b", "b"]));
    complete(&mut options, &first);
    assert_eq!(options, lists(list(&["c", "a", "d", "e"]), list(&["b"])));

    let mut options = Value::map([]);
    complete(&mut options, &first);
    assert_eq!(options, lists(list(&["a", "b", "c", "d", "e"]), list(&[])));
}
