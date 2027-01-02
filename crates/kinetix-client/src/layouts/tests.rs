// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::time::Instant;

use super::*;
use crate::arguments::Arguments;
use crate::panels::Panels;
use crate::split::Split;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Player {
    stage: Stage,
    layouts: Layouts,
    split: Split,
    panels: Panels,
}

impl Player {
    fn new(folder: &std::path::Path) -> Self {
        let given = ["--root", PROJECT, "--open", "options", "--language", "en"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let layouts = Layouts::new(Some(Kept::open(Some(folder.to_owned()))));
        Self { stage, layouts, split: Split::default(), panels: Panels::default() }
    }

    fn enter(&mut self, character: &str) {
        self.layouts.enter(character, &mut self.stage);
        self.show();
    }

    fn show(&mut self) {
        self.split.open(&mut self.stage, &self.layouts);
        self.panels.open(&mut self.stage, &self.layouts);
        self.step();
    }

    fn leave(&mut self) {
        Split::close(&mut self.stage);
        self.panels.close(&mut self.stage);
        self.layouts.leave(&mut self.stage);
        self.step();
    }

    /// As the window does.
    fn step(&mut self) {
        self.stage.update();
        if self.layouts.update(&mut self.stage) {
            self.panels.close(&mut self.stage);
            return self.show();
        }
        self.split.update(Instant::now(), &mut self.stage, &self.layouts);
        self.panels.update(Instant::now(), &mut self.stage, &self.layouts);
        self.stage.update();
    }

    fn set(&mut self, path: &str, value: Value) {
        self.stage.change(path, value);
        self.step();
    }

    fn open(&mut self, panel: &str) {
        self.stage.open_window(panel);
        self.step();
    }

    /// Bars at the left, who grows, and the open panels.
    fn look(&self) -> (usize, String, Vec<String>) {
        let places = self.stage.interface.panel_places();
        let open = places.into_iter().filter(|place| place.open).map(|place| place.name).collect();
        (self.stage.interface.bars().0, self.stage.text("layout.grows"), open)
    }
}

fn look(left: usize, grows: &str, panels: &[&str]) -> (usize, String, Vec<String>) {
    (left, grows.into(), panels.iter().map(ToString::to_string).collect())
}

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("kinetix-layouts-{name}-{}", std::process::id()))
}

#[test]
fn each_character_has_its_own() {
    let folder = folder("each");
    let mut player = Player::new(&folder);
    player.enter("Ana Bela");
    player.set("layout.sidebars.left", Value::Number(1.0));
    player.set("layout.grows", Value::Text("chat".into()));
    player.open("skills");
    let ana = look(1, "chat", &["skills"]);
    assert_eq!(player.look(), ana);
    player.leave();
    assert!(!player.stage.interface.is_open("skills"));
    // A new one starts with the last layout, and what it changes is only of it.
    player.enter("Rui");
    assert_eq!(player.look(), ana);
    assert_eq!(player.stage.text("layout.profiles.from"), "Ana Bela");
    player.stage.close("skills");
    player.set("layout.sidebars.left", Value::Number(0.0));
    player.set("layout.grows", Value::Text("both".into()));
    player.open("third-panel");
    let rui = look(0, "both", &["third-panel"]);
    assert_eq!(player.look(), rui);
    player.leave();
    player.enter("Ana Bela");
    assert_eq!(player.look(), ana);

    // The same after the client is closed, however the server writes the name.
    let mut again = Player::new(&folder);
    again.enter("RUI");
    assert_eq!(again.look(), rui);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn one_is_copied_or_used_by_all() {
    let folder = folder("copied");
    let mut player = Player::new(&folder);
    player.enter("Ana");
    assert!(player.stage.interface.area("#copy-layout").is_none());
    player.set("layout.sidebars.left", Value::Number(2.0));
    player.open("skills");
    player.leave();
    player.enter("Rui");
    player.stage.close("skills");
    player.set("layout.sidebars.left", Value::Number(0.0));
    let (ana, rui) = (look(2, "map", &["skills"]), look(0, "map", &[]));
    assert_eq!(player.look(), rui);
    player.stage.click("#copy-layout").unwrap();
    player.step();
    assert_eq!(player.look(), ana);
    player.stage.close("skills");
    player.set("layout.sidebars.left", Value::Number(1.0));

    // With one for all, it is the one on the screen, and the others keep theirs for later.
    let shared = look(1, "map", &[]);
    player.stage.click("#same-layout").unwrap();
    player.step();
    assert_eq!(player.look(), shared);
    player.leave();
    let mut again = Player::new(&folder);
    again.enter("Ana");
    assert_eq!(again.look(), shared);
    again.stage.click("#same-layout").unwrap();
    again.step();
    assert_eq!(again.look(), ana);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn nothing_of_the_game_is_over_a_dialog() {
    let folder = folder("over");
    let mut player = Player::new(&folder);
    crate::talk::Talk::open(&mut player.stage);
    player.enter("Ana");
    let tabs = player.stage.interface.area("#chat .bar").unwrap();
    let dialog = player.stage.interface.area("#options").unwrap();
    let (x, y) = (dialog.x + 200.0, tabs.y + tabs.height / 2.0);
    assert!(y < dialog.bottom());
    player.stage.interface.pointer_moved(x, y);
    assert!(player.stage.interface.is_over("options") && !player.stage.interface.is_over("chat"));
    let list = "#options select > .head";
    player.stage.click(list).unwrap();
    player.step();
    assert!(player.stage.interface.area("#options select > .list").is_some());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn no_part_of_a_window_is_over_the_window_in_front_of_it() {
    let folder = folder("windows");
    let mut player = Player::new(&folder);
    player.enter("Ana");
    player.stage.close("options");
    player.open("outfit");
    let tabs = player.stage.interface.area("#outfit .color-tabs").unwrap();
    let (x, y) = (tabs.x + tabs.width / 4.0, tabs.y + tabs.height / 2.0);
    player.stage.interface.pointer_moved(x, y);
    assert!(player.stage.interface.is_over("outfit"));
    player.open("options");
    assert!(player.stage.interface.area("#options").unwrap().contains(kinetix_render::Point { x, y }));
    player.stage.interface.pointer_moved(x, y);
    assert!(player.stage.interface.is_over("options"));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn no_name_leaves_the_folder_or_has_the_file_of_another() {
    let file = |name| file_of(name).map(|file| file.file_name().unwrap().to_str().unwrap().to_owned());
    assert_eq!(file("Ana Bela").unwrap(), "character-ana_bela.toml");
    assert_eq!(file("../../ana").unwrap(), "character-%2e%2e%2f%2e%2e%2fana.toml");
    assert_ne!(file("Ana_Bela"), file("Ana Bela"));
    assert_ne!(file("Jo\u{e3}o"), file("Joao"));
    assert!(file("").is_none() && file(&"\u{e3}".repeat(200)).is_none());
}

#[test]
fn bad_files_are_as_if_they_were_not_there() {
    let folder = folder("bad");
    let inside = folder.join(FOLDER);
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::write(folder.join("settings.toml"), "same-layout = 'yes'").unwrap();
    std::fs::write(inside.join("character-ana.toml"), "[panels").unwrap();
    std::fs::write(inside.join("character-rui.toml"), "name = 'Someone Else'").unwrap();
    std::fs::write(inside.join("other.txt"), [0xFF; 90]).unwrap();
    std::fs::create_dir(inside.join("character-eva.toml")).unwrap();
    let mut player = Player::new(&folder);
    player.enter("Ana");
    assert_eq!(player.look(), look(0, "map", &[]));
    assert!(player.stage.text("layout.profiles.others").is_empty());
    player.set("layout.profiles.copy", Value::Text("../settings".into()));
    player.set("layout.sidebars.left", Value::Number(1.0));
    player.leave();
    // Not even with a folder where the file should be.
    player.enter("Eva");
    assert_eq!(player.look().0, 0);
    player.leave();
    player.enter("Ana");
    assert_eq!(player.look().0, 1);
    std::fs::remove_dir_all(&folder).unwrap();
}
