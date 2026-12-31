// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Addons in the real windows, without a graphics card.

use std::path::Path;
use std::time::Duration;

use kinetix_script::{ChatCommand, Command};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const MANIFEST: &str = "id = 'mine'\nname = 'Mine'\nversion = '1'\nauthor = 'Ana'\napi = 1\n";
const WINDOW: &str =
    "<side-panel id=\"mine\" title=\"Mine\" dock=\"left\"><button id=\"go\" text=\"Go\" /></side-panel>";

/// The folder of a player, which goes away with the test.
struct Player(PathBuf);

impl Player {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("kinetix-addons-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        Self(folder)
    }

    /// An addon called `mine`, with these files over the ones that work.
    fn write(&self, files: &[(&str, &str)]) {
        let folder = self.0.join("addons/mine");
        let _ = std::fs::remove_dir_all(&folder);
        for (name, text) in [("addon.toml", MANIFEST), ("mine.ui", WINDOW)].iter().chain(files) {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    fn open(&self, language: &str) -> Stage {
        let given = ["--root", PROJECT, "--language", language, "--open", "options"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1280, 720, 1.0);
        stage.open_addons(Some(Kept::open(Some(self.0.clone()))));
        stage.change("options.page", Value::Text("addons".into()));
        stage.update();
        stage
    }

    /// With `mine` on.
    fn start(&self) -> Stage {
        let mut stage = self.open("en");
        stage.turn_addon("mine", true);
        stage.update();
        stage
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn read(stage: &Stage, path: &str) -> Value {
    stage.store.borrow().get(path).cloned().unwrap_or_default()
}

fn click(stage: &mut Stage, selector: &str) {
    stage.click(selector).unwrap_or_else(|| panic!("{selector}"));
    stage.update();
}

fn shown(stage: &Stage, id: &str, field: &str) -> String {
    let Value::List(list) = read(stage, "addon-list") else { panic!("no addons") };
    let text = |addon: &Value, name: &str| match addon {
        Value::Map(addon) => addon[name].to_string(),
        _ => String::new(),
    };
    list.iter().find(|addon| text(addon, "id") == id).map(|addon| text(addon, field)).unwrap()
}

fn said(stage: &mut Stage) -> Vec<String> {
    let asked = std::mem::take(&mut stage.requests).into_iter();
    asked
        .filter_map(|one| if let Command::Chat(ChatCommand::Say { text, .. }) = one { Some(text) } else { None })
        .collect()
}

#[test]
fn the_example_is_allowed_used_kept_and_turned_off() {
    let player = Player::new("example");
    let mut stage = player.open("pt");
    assert_eq!(shown(&stage, "quick-phrases", "state"), "off");
    click(&mut stage, ".turn-on");
    assert!(stage.interface.is_open("addon-request") && !stage.interface.is_open("quick-phrases"));
    assert!(stage.interface.texts().any(|text| text.starts_with("Falar no chat")));
    click(&mut stage, "#addon-request #cancel");
    assert_eq!(shown(&stage, "quick-phrases", "state"), "off");
    click(&mut stage, ".turn-on");
    click(&mut stage, "#allow");
    assert_eq!(shown(&stage, "quick-phrases", "state"), "on");
    assert!(stage.interface.is_open("quick-phrases") && !stage.interface.is_open("addon-request"));
    assert!(stage.interface.texts().any(|text| text == "Frases rápidas"));
    stage.close("options");

    click(&mut stage, "#new");
    stage.interface.write("Bom dia!");
    click(&mut stage, "#add");
    assert_eq!(said(&mut stage), [""; 0]);
    click(&mut stage, ".say");
    assert_eq!(said(&mut stage), ["Bom dia!"]);
    assert!(stage.wake_at().is_some());
    stage.close_addons();

    let mut stage = player.open("en");
    assert_eq!(shown(&stage, "quick-phrases", "state"), "on");
    assert_eq!(read(&stage, "addons.quick-phrases.saved.phrases.0"), Value::Text("Bom dia!".into()));
    click(&mut stage, ".open-addon");
    assert!(stage.interface.is_open("quick-phrases"));
    click(&mut stage, ".turn-off");
    assert!(!stage.interface.is_open("quick-phrases"));
    assert_eq!(read(&stage, "addons.quick-phrases"), Value::Nil);
    assert_eq!(shown(&player.open("en"), "quick-phrases", "state"), "off");
    assert!(player.0.join("addons-data/quick-phrases.toml").is_file());
}

#[test]
fn a_mistake_leaves_only_that_addon_out() {
    let player = Player::new("mistakes");
    let window = |inside: &str| format!("<side-panel id=\"mine\" title=\"Mine\" dock=\"left\">{inside}</side-panel>");
    let cases = [
        ("addon.toml", "id = 'other'".to_owned(), "name of the folder"),
        ("mine.ui", window("<label text=\"{secret.password}\" />"), "no permission to read 'secret.password'"),
        ("mine.ui", window("<label text=\"{chat.lines}\" />"), "no permission"),
        ("mine.ui", window("<lines of=\"{chat.lines}\" />"), "no permission"),
        ("mine.ui", window("<label if=\"{account}\" text=\"a\" />"), "no permission"),
        ("mine.ui", window("<label for=\"one in addon-list\" text=\"{one.name}\" />"), "no permission"),
        ("mine.ui", window("<label text=\"{tr('a.' + login.email)}\" />"), "no permission"),
        ("mine.ui", window("<label text=\"{addons.quick-phrases.text}\" />"), "no permission"),
        ("mine.ui", window("<input value=\"{options.language}\" />"), "only changes what is in 'own'"),
        ("mine.ui", window("<search value=\"{options.language}\" />"), "no permission"),
        ("mine.ui", window("<button text=\"a\" set=\"{own.a}\" to=\"{secret.password}\" />"), "no permission"),
        ("mine.ui", window("<button text=\"a\" toggle=\"{options.advanced}\" />"), "only changes"),
        ("mine.ui", window("<input value=\"{own.a}\" main=\"\" />"), "cannot use it"),
        ("mine.ui", "<dialog id=\"mine\" title=\"a\" modal=\"\" />".to_owned(), "cannot use it"),
        ("mine.ui", "<column id=\"mine\" dock=\"bottom\" />".to_owned(), "over the map or in the center"),
        ("mine.ui", "<column id=\"login\" />".to_owned(), "must be the one of the file"),
        ("login.ui", "<column id=\"login\" />".to_owned(), "must begin with 'mine'"),
        ("mine.ui", "<column id=\"mine\"".to_owned(), "mine.ui"),
        ("mine.css", ":root { --text-dialog: #ff0000; }".to_owned(), "foundation"),
        ("mine.css", ".a { widht: 2px; }".to_owned(), "widht"),
        ("locales/en.toml", "title = 3".to_owned(), "must be a text"),
        ("main.luau", "state.get('player.level')".to_owned(), "needs 'read.player'"),
        ("main.luau", "client.log_out()".to_owned(), "main.luau"),
        ("main.luau", "while true do end".to_owned(), "main.luau"),
        ("main.luau", "x =".to_owned(), "main.luau"),
    ];
    let mut stage = player.open("en");
    stage.turn_addon("quick-phrases", true);
    for (file, text, reason) in cases {
        player.write(&[(file, &text)]);
        stage.turn_addon("mine", true);
        stage.update();
        // What is wrong in the manifest does not even start.
        let detail = shown(&stage, "mine", "detail");
        assert!(detail.contains(reason), "{file} {text}: {detail}");
        assert_eq!(shown(&stage, "mine", "state"), "broken", "{text}");
        assert!(!stage.interface.is_open("mine"), "{text}");
        stage.close("file-errors");
        stage.update();
        // The others still work.
        assert_eq!(shown(&stage, "quick-phrases", "state"), "on", "{text}");
    }
}

#[test]
fn style_and_texts_of_an_addon_stay_in_it() {
    let player = Player::new("apart");
    player.write(&[
        ("mine.css", "side-panel { height: 90px; } button { width: 150px; }"),
        (
            "mine.ui",
            "<side-panel id=\"mine\" title=\"{tr('mine.title')}\" dock=\"left\"><button text=\"a\" /></side-panel>",
        ),
        // Only in one language, that is not the one of who plays.
        ("locales/pt.toml", "title = 'Meu'"),
    ]);
    let before = player.open("en").interface.area("#options #ok").unwrap();
    let stage = player.start();
    assert_eq!(stage.interface.area("#options #ok").unwrap(), before);
    assert_eq!(stage.interface.area("#mine button").unwrap().width, 150.0);
    assert!(stage.interface.texts().any(|text| text == "Meu"));
}

#[test]
fn who_keeps_failing_is_stopped_and_can_be_tried_again() {
    let player = Player::new("failing");
    for (source, clicks) in [
        ("ui.window('mine'):on('click', '#go', function() error('no') end)", MOST_MISTAKES),
        ("ui.window('mine'):on('click', '#go', function() while true do end end)", 3),
    ] {
        player.write(&[("main.luau", source)]);
        let mut stage = player.start();
        stage.close("options");
        for number in 0..clicks {
            assert!(stage.interface.is_open("mine"), "{source} {number}");
            click(&mut stage, "#mine #go");
            stage.close("file-errors");
        }
        assert!(!stage.interface.is_open("mine"), "{source}");
        assert_eq!(shown(&stage, "mine", "problem"), "stopped");
        assert_eq!(stage.scripts.iter().filter(|running| running.addon.is_some()).count(), 0);
        // Reading the files again does not bring it back; the player does.
        stage.reload();
        assert_eq!(shown(&stage, "mine", "problem"), "stopped");
        stage.turn_addon("mine", true);
        assert!(stage.interface.is_open("mine"));
    }
}

#[test]
fn who_asks_for_more_waits_for_the_player() {
    let player = Player::new("more");
    player.write(&[("main.luau", "state.set('own.saved.a', 1)")]);
    drop(player.start());
    player.write(&[("addon.toml", &format!("{MANIFEST}permissions = ['read.player']"))]);
    let mut stage = player.open("en");
    assert_eq!(shown(&stage, "mine", "problem"), "asks-more");
    // Even with an official window over it, there is nothing of it to open.
    stage.open_addon("mine");
    assert!(!stage.interface.is_open("mine"));
    stage.turn_addon("mine", true);
    assert_eq!(shown(&stage, "mine", "state"), "on");
    assert_eq!(shown(&player.open("en"), "mine", "state"), "on");
    player.write(&[("addon.toml", &MANIFEST.replace("api = 1", "api = 2"))]);
    let stage = player.open("en");
    assert_eq!((shown(&stage, "mine", "problem"), shown(&stage, "mine", "detail")), ("api".into(), "2".into()));
}

#[test]
fn outside_the_game_an_addon_shows_nothing() {
    let player = Player::new("outside");
    let source = "ui.window('mine'):open() state.watch('client.playing', function() ui.window('mine'):open() end)";
    let window = "<dialog id=\"mine\" title=\"Mine\"><label text=\"a\" /></dialog>";
    player.write(&[("main.luau", source), ("mine.ui", window)]);
    let mut stage = player.start();
    assert!(stage.interface.is_open("mine"));
    stage.mark_outside(true);
    stage.update();
    assert!(!stage.interface.is_open("mine"));
    stage.open_addon("mine");
    assert!(!stage.interface.is_open("mine"));
    stage.mark_outside(false);
    stage.update();
    assert!(stage.interface.is_open("mine"));
}

#[test]
fn what_is_kept_has_a_limit_and_is_written_after_a_rest() {
    let player = Player::new("limit");
    player.write(&[(
        "main.luau",
        "ui.window('mine'):on('click', '#go', function()
        state.set('own.saved.text', string.rep('x', 100000)) end)",
    )]);
    let mut stage = player.start();
    stage.close("options");
    let now = Instant::now();
    stage.change("addons.mine.saved.count", Value::Number(1.5));
    stage.tell_changes(now);
    let file = player.0.join("addons-data/mine.toml");
    assert!(!file.is_file());
    stage.tell_changes(now + Duration::from_secs(2));
    let kept = std::fs::read_to_string(&file).unwrap();
    assert!(kept.contains("1.5"), "{kept}");
    click(&mut stage, "#go");
    stage.tell_changes(Instant::now() + Duration::from_secs(2));
    assert!(stage.interface.is_open("file-errors"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), kept);
}

#[test]
fn files_are_read_again_when_they_change() {
    let player = Player::new("again");
    player.write(&[]);
    let mut stage = player.start();
    player.write(&[("mine.ui", &WINDOW.replace("Go", "Changed"))]);
    stage.reload();
    stage.update();
    assert!(stage.interface.is_open("mine") && stage.interface.texts().any(|text| text == "Changed"));
    std::fs::remove_dir_all(player.0.join("addons/mine")).unwrap();
    stage.reload();
    stage.update();
    assert!(!stage.interface.is_open("mine"));
}

/// Every addon that comes with the client opens and has its texts in every language.
#[test]
fn every_example_works_in_every_language() {
    let player = Player::new("every");
    for folder in std::fs::read_dir(Path::new(PROJECT).join("addons")).unwrap() {
        let id = folder.unwrap().file_name().to_string_lossy().into_owned();
        for language in ["en", "pt"] {
            let mut stage = player.open(language);
            stage.turn_addon(&id, true);
            stage.update();
            assert_eq!(shown(&stage, &id, "state"), "on", "{}", shown(&stage, &id, "detail"));
            let raw = |text: &&str| text.starts_with(&format!("{id}.")) || text.contains("addons.");
            assert_eq!(stage.interface.texts().find(raw), None, "{language}");
            assert_eq!(stage.interface.problems().next(), None);
        }
    }
}

#[test]
fn the_first_addon_of_the_documentation_works() {
    let page = std::fs::read_to_string(Path::new(PROJECT).join("docs/addons.md")).unwrap();
    let part = page.split("## A first addon").nth(1).unwrap().split("\n## ").next().unwrap();
    let player = Player::new("documentation");
    let mut written = 0;
    // The name of a file between ` and, after it, what it has.
    let pieces: Vec<_> = part.split("```").collect();
    for [before, block] in pieces.as_chunks::<2>().0 {
        let name = before.rsplit('`').nth(1).unwrap();
        let text = block.split_once('\n').unwrap().1;
        let path = player.0.join("addons/hello").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        written += 1;
    }
    assert_eq!(written, 5);
    let mut stage = player.open("en");
    stage.turn_addon("hello", true);
    stage.update();
    assert!(stage.interface.is_open("hello"), "{} {:?}", stage.text("file-errors.0"), read(&stage, "addon-list"));
    click(&mut stage, "#hello #more");
    click(&mut stage, "#hello #more");
    assert!(stage.interface.texts().any(|text| text == "Pressed: 2"), "{:?}", read(&stage, "addon-list"));
}
