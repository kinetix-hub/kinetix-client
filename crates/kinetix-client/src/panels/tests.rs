// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};

use kinetix_render::Rect;

use super::*;
use crate::arguments::Arguments;
use crate::settings::Kept;
use crate::split::Split;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const ALL: [&str; 3] = ["first-panel", "second-panel", "third-panel"];

struct Player {
    stage: Stage,
    layouts: Layouts,
    split: Split,
    panels: Panels,
    now: Instant,
}

impl Player {
    fn new(width: u32, height: u32, kept: Option<Kept>) -> Self {
        let given = ["--root", PROJECT, "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(width, height, 1.0);
        let layouts = Layouts::new(kept);
        let mut split = Split::default();
        split.open(&mut stage, &layouts);
        let mut panels = Panels::default();
        stage.update();
        panels.open(&mut stage, &layouts);
        // It is around the buttons of the bars, and must not take their presses.
        stage.open_window("status-bar");
        let mut new = Self { stage, layouts, split, panels, now: Instant::now() };
        new.step();
        new
    }

    fn step(&mut self) {
        self.stage.update();
        self.split.update(self.now, &mut self.stage, &self.layouts);
        self.panels.update(self.now, &mut self.stage, &self.layouts);
        self.stage.update();
    }

    fn open(&mut self, panels: &[&str]) {
        for panel in panels {
            self.stage.open_window(panel);
            self.step();
        }
    }

    fn area(&self, part: &str) -> Rect {
        self.stage.interface.area(part).unwrap_or_else(|| panic!("{part}"))
    }

    fn click(&mut self, part: &str) {
        self.stage.click(part).unwrap();
        self.step();
    }

    /// Takes a panel by its title, or by its bottom, and moves it in small steps.
    fn pull(&mut self, panel: &str, part: &str, by: (f32, f32)) {
        let area = self.area(&format!("#{panel} > {part}"));
        let (x, y) = (area.x + 30.0, area.y + 2.0);
        self.stage.interface.pointer_moved(x, y);
        self.stage.interface.pointer_pressed();
        for step in 1..=20 {
            let share = step as f32 / 20.0;
            self.stage.interface.pointer_moved(x + by.0 * share, y + by.1 * share);
            self.step();
        }
    }

    fn let_go(&mut self) {
        self.stage.interface.pointer_released();
        for _ in 0..10 {
            self.now += Duration::from_millis(16);
            self.stage.interface.tick(self.now);
            self.step();
        }
    }

    fn names(&self) -> Vec<String> {
        let places = self.stage.interface.panel_places();
        places.into_iter().filter(|place| place.open).map(|place| place.name.replace("-panel", "")).collect()
    }
}

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("kinetix-panels-{name}-{}", std::process::id()))
}

fn kept(folder: &Path) -> Option<Kept> {
    Some(Kept::open(Some(folder.to_owned())))
}

#[test]
fn bars_open_and_close_at_each_side_while_the_game_has_room() {
    let mut player = Player::new(1366, 768, None);
    let game = player.area("#game");
    assert_eq!((game.x, game.width), (0.0, 1366.0 - 176.0));
    player.click("#sidebars .left > .add");
    assert_eq!((player.area("#game").x, player.area("#game").width), (176.0, 1366.0 - 352.0));
    player.click("#sidebars .right > .add");
    player.click("#sidebars .right > .add");
    player.click("#sidebars .left > .add");
    assert_eq!(player.stage.interface.bars(), (2, 3));
    assert!(player.area("#game").width >= 480.0);
    player.click("#sidebars .left > .add");
    assert_eq!(player.stage.interface.bars(), (2, 3));
    // What does not fit is not shown, and comes back.
    player.stage.set_view(1020, 650, 1.0);
    player.step();
    assert_eq!(player.area("#game").width, 1020.0 - 3.0 * 176.0);
    player.stage.set_view(1366, 768, 1.0);
    player.step();
    assert_eq!(player.area("#game").width, 1366.0 - 5.0 * 176.0);
    for _ in 0..9 {
        player.click("#sidebars .right > .remove");
        player.click("#sidebars .left > .remove");
    }
    let (left, right) = player.stage.interface.bars();
    assert_eq!(left + right, 1);
}

#[test]
fn panels_shrink_from_the_bottom_and_then_close() {
    let mut player = Player::new(1366, 768, None);
    player.stage.change("layout.sidebars.left", Value::Number(0.0));
    player.open(&["skills", "first-panel", "second-panel"]);
    let heights = |player: &Player| ["skills", "first-panel"].map(|name| player.area(&format!("#{name}")).height);
    assert_eq!(heights(&player), [219.0, 180.0]);
    player.stage.set_view(1366, 340, 1.0);
    player.step();
    assert_eq!(heights(&player)[1], 80.0);
    assert_eq!(player.names(), ["skills", "first", "second"]);
    // They were only pushed: with room again they are as before.
    player.stage.set_view(1366, 768, 1.0);
    player.step();
    assert_eq!(heights(&player), [219.0, 180.0]);
    player.stage.set_view(1366, 180, 1.0);
    player.step();
    assert_eq!(player.names(), ["skills", "first"]);
    assert_eq!(player.stage.text("layout.sidebars.closed"), "Second panel");
    player.now += NOTICE;
    player.step();
    assert_eq!(player.stage.text("layout.sidebars.closed"), "");
    // Who opens gets the room.
    player.open(&["third-panel"]);
    assert_eq!(player.names(), ["skills", "third"]);
}

#[test]
fn a_panel_is_carried_inside_its_bar_to_another_and_over_the_game() {
    let mut player = Player::new(1366, 768, None);
    player.stage.change("layout.sidebars.left", Value::Number(1.0));
    player.step();
    player.open(&["skills", "first-panel", "third-panel"]);
    player.pull("skills", ".header", (3.0, 130.0));
    // The others make room at once, and it is still under the pointer.
    assert_eq!(player.names(), ["first", "skills", "third"]);
    assert_eq!((player.area("#skills").x, player.area("#skills").y), (1190.0, 130.0));
    player.let_go();
    assert_eq!((player.area("#first-panel").y, player.area("#skills").y), (0.0, 180.0));

    player.pull("skills", ".header", (-1190.0, -100.0));
    assert_eq!((player.area("drop-place").x, player.area("drop-place").width), (0.0, 176.0));
    player.let_go();
    assert!(player.stage.interface.area("drop-place").is_none());
    assert_eq!((player.area("#skills").x, player.area("#skills").y), (0.0, 0.0));
    assert_eq!(player.names(), ["skills", "first", "third"]);

    player.pull("first-panel", ".header", (-400.0, 300.0));
    player.let_go();
    let floating = player.area("#first-panel");
    assert_eq!((floating.x, floating.y), (790.0, 300.0));
    assert_eq!(player.area("#third-panel").y, 0.0);
    // It keeps its distance to the nearest corner.
    player.stage.set_view(1466, 868, 1.0);
    player.step();
    assert_eq!((player.area("#first-panel").x, player.area("#first-panel").y), (890.0, 400.0));
    player.pull("first-panel", ".header", (450.0, 0.0));
    player.let_go();
    assert_eq!(player.area("#first-panel").x, 1290.0);
}

#[test]
fn a_panel_is_made_higher_and_folded() {
    let mut player = Player::new(1366, 600, None);
    player.open(&["skills", "first-panel"]);
    player.pull("skills", ".sizer", (0.0, 60.0));
    player.let_go();
    assert_eq!(player.area("#skills").height, 279.0);
    player.pull("skills", ".sizer", (0.0, 2_000.0));
    player.let_go();
    let (skills, first) = (player.area("#skills"), player.area("#first-panel"));
    // Never more than what it shows, nor less than the least of the others.
    let last = player.stage.interface.area("#skills > .content").unwrap();
    assert!(first.height >= 80.0 && first.bottom() <= 600.0 && skills.bottom() <= first.y, "{skills:?} {last:?}");
    player.pull("skills", ".sizer", (0.0, -2_000.0));
    player.let_go();
    assert_eq!(player.area("#skills").height, 57.0);

    let height = player.area("#first-panel").height;
    player.click("#first-panel .minimize");
    assert_eq!(player.area("#first-panel").height, 19.0);
    let title = player.area("#first-panel .title");
    player.stage.interface.pointer_moved(title.x + 5.0, title.y + 5.0);
    player.stage.interface.pointer_pressed();
    player.stage.interface.pointer_pressed_twice();
    player.stage.interface.pointer_released();
    player.step();
    assert_eq!(player.area("#first-panel").height, height);
}

#[test]
fn everything_is_as_it_was_when_the_client_opens_again() {
    let folder = folder("again");
    let mut player = Player::new(1366, 768, kept(&folder));
    player.stage.change("layout.sidebars.left", Value::Number(1.0));
    player.step();
    player.open(&ALL);
    player.pull("third-panel", ".header", (-500.0, 200.0));
    player.let_go();
    player.pull("first-panel", ".sizer", (0.0, -50.0));
    player.let_go();
    player.click("#second-panel .minimize");
    player.stage.close("second-panel");
    player.step();
    let look = |player: &Player| ["#first-panel", "#third-panel", "#game"].map(|part| player.area(part));
    let before = look(&player);
    let mut again = Player::new(1366, 768, kept(&folder));
    assert_eq!(look(&again), before);
    assert_eq!(again.names(), ["first", "third"]);
    // A closed one comes back to where it was.
    again.open(&["second-panel"]);
    assert_eq!((again.area("#second-panel").x, again.area("#second-panel").height), (0.0, 19.0));
    // And files read again change nothing.
    let before = look(&again);
    again.stage.reload();
    again.step();
    assert_eq!(look(&again), before);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_bad_file_opens_only_what_is_a_panel() {
    let folder = folder("bad");
    std::fs::create_dir_all(&folder).unwrap();
    let text = r#"
[panels]
left = -3
right = 99
list = [
    { name = "options", open = true }, { name = "nothing", open = true }, { open = true }, 7,
    { name = "skills", open = true, bar = 70, height = -5.0, x = nan, y = 3.0 },
    { name = "skills", open = true, side = "left" },
]"#;
    std::fs::write(folder.join("settings.toml"), text).unwrap();
    let player = Player::new(1366, 768, kept(&folder));
    assert_eq!(player.names(), ["skills"]);
    assert_eq!(player.stage.interface.bars(), (0, MOST_BARS));
    assert!(!player.stage.interface.is_open("options") && !player.stage.interface.is_open("file-errors"));
    std::fs::remove_dir_all(&folder).unwrap();
}
