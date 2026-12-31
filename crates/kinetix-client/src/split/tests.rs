// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};

use kinetix_ui::Cursor;

use super::*;
use crate::arguments::Arguments;
use crate::settings::Kept;
use crate::talk::Talk;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Player {
    stage: Stage,
    layouts: Layouts,
    split: Split,
    now: Instant,
}

impl Player {
    fn new(width: u32, height: u32, scale: f32, kept: Option<Kept>) -> Self {
        let given = ["--root", PROJECT].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        let layouts = Layouts::new(kept);
        let mut split = Split::default();
        split.open(&mut stage, &layouts);
        Talk::open(&mut stage);
        let mut new = Self { stage, layouts, split, now: Instant::now() };
        new.size(width, height, scale);
        new
    }

    fn size(&mut self, width: u32, height: u32, scale: f32) {
        self.stage.set_view(width, height, scale);
        self.step();
    }

    fn step(&mut self) {
        self.stage.update();
        self.split.update(self.now, &mut self.stage, &self.layouts);
        self.stage.update();
    }

    fn area(&self, part: &str) -> Rect {
        self.stage.interface.area(part).unwrap_or_else(|| panic!("{part}"))
    }

    /// Takes the bar and moves it, without letting it go.
    fn pull(&mut self, down: f32) {
        let bar = self.area(".bar");
        let (x, y) = (bar.x + 300.0, bar.y + 3.0);
        self.stage.interface.pointer_moved(x, y);
        self.stage.interface.pointer_pressed();
        self.step();
        self.stage.interface.pointer_moved(x, y + down);
        self.step();
    }

    fn let_go(&mut self) {
        self.stage.interface.pointer_released();
        self.step();
    }
}

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("kinetix-split-{name}-{}", std::process::id()))
}

fn kept(folder: &Path) -> Option<Kept> {
    Some(Kept::open(Some(folder.to_owned())))
}

#[test]
fn the_bar_follows_the_pointer() {
    let mut player = Player::new(1366, 768, 1.0, None);
    let (map, chat) = (player.area("#map"), player.area("#chat"));
    assert_eq!((chat.height, map.height), (200.0, 768.0 - 207.0));
    player.pull(-100.0);
    assert_eq!((player.area("#map").height, player.area("#chat").height), (map.height - 100.0, 300.0));
    // Past where it can go, and back.
    player.stage.interface.pointer_moved(300.0, 2_000.0);
    player.step();
    assert!((90.0..91.0).contains(&player.area("#chat").height), "{:?}", player.area("#chat"));
    player.stage.interface.pointer_moved(300.0, -500.0);
    player.step();
    assert_eq!(player.area("#map").height, 176.0 + 10.0);
    player.let_go();
    // It is not held anymore.
    player.stage.interface.pointer_moved(300.0, 500.0);
    player.step();
    assert_eq!(player.area("#map").height, 186.0);
}

#[test]
fn the_map_sticks_to_whole_sizes() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let game = Rect::new(0.0, 0.0, 3_000.0, 2_000.0);
        for (times, moved) in [(1.0, 17.0), (2.0, -17.0), (3.0, 10.0)] {
            let exact = 352.0 * times + 2.0 * map::margin(scale);
            if exact < 176.0 * scale {
                continue;
            }
            let height = fit(exact + moved, game, BAR, scale);
            let place = map::framed(Rect::new(0.0, 0.0, game.width, height), scale, false);
            assert_eq!((place.width, place.height), (480.0 * times, 352.0 * times), "{scale} {times}");
            assert!((fit(exact + 30.0, game, BAR, scale) - exact - 30.0).abs() <= 1.0);
        }
    }
    // Also on the screen, where the sizes are divided by the scale and multiplied again.
    let mut player = Player::new(1_920, 1_080, 1.25, None);
    let now = player.stage.map_place().height;
    player.pull(704.0 - now + 9.0);
    assert_eq!(player.stage.map_place().height, 704.0);
    assert_eq!(player.stage.text("layout.zoom"), "200");
}

#[test]
fn a_narrow_window_gives_the_rest_to_the_chat() {
    let player = Player::new(1_020, 1_000, 1.0, None);
    let (map, place) = (player.area("#map"), player.stage.map_place());
    assert!((map.height - place.height - 10.0).abs() <= 1.0 && place.width >= 832.0, "{map:?} {place:?}");
    assert!(player.area("#chat").height > 350.0);
    // The frame is just outside the map.
    let edge = player.area(".edge");
    assert_eq!((edge.x, edge.y), (place.x - 1.0, place.y - 1.0));
    assert_eq!((edge.width, edge.height), (place.width + 2.0, place.height + 2.0));
}

#[test]
fn who_grows_with_the_window_is_chosen() {
    let mut player = Player::new(1_700, 700, 1.0, None);
    let heights = |player: &Player| (player.area("#map").height, player.area("#chat").height);
    assert_eq!(heights(&player), (493.0, 200.0));
    player.size(1_700, 800, 1.0);
    assert_eq!(heights(&player), (593.0, 200.0));
    player.size(1_700, 700, 1.0);
    // The button is only there after the bar is held.
    assert!(player.stage.click("#grows").is_none());
    player.pull(0.0);
    player.let_go();
    player.stage.click("#grows").unwrap();
    player.step();
    assert_eq!(player.stage.text("layout.grows"), "chat");
    player.size(1_700, 800, 1.0);
    assert_eq!(heights(&player), (493.0, 300.0));
    player.stage.click("#grows").unwrap();
    player.step();
    assert_eq!(player.stage.text("layout.grows"), "both");
    player.size(1_700, 700, 1.0);
    let (map, chat) = heights(&player);
    assert!((map / chat - 493.0 / 300.0).abs() < 0.02, "{map} {chat}");
}

#[test]
fn the_tip_goes_away_after_the_pointer() {
    let mut player = Player::new(1_366, 768, 1.0, None);
    assert_eq!(player.stage.interface.cursor(), Cursor::Arrow);
    player.pull(-40.0);
    assert_eq!(player.stage.interface.cursor(), Cursor::ResizeVertical);
    let (tip, bar) = (player.area(".tip"), player.area(".bar"));
    assert!((tip.x + 30.0 - 300.0).abs() <= 1.0 && tip.y == bar.y - 22.0, "{tip:?} {bar:?}");
    player.let_go();
    assert!(player.stage.interface.area(".tip").is_some() && player.split.wake_at().is_none());
    player.stage.interface.pointer_moved(10.0, 10.0);
    player.step();
    assert!(player.stage.interface.area(".tip").is_some());
    player.now = player.split.wake_at().unwrap();
    player.step();
    assert!(player.stage.interface.area(".tip").is_none() && player.split.wake_at().is_none());
}

#[test]
fn what_was_chosen_is_remembered() {
    let folder = folder("kept");
    let mut player = Player::new(1_366, 768, 1.0, kept(&folder));
    player.pull(-60.0);
    player.let_go();
    // A small window for a moment does not change what was chosen.
    player.size(1_020, 400, 1.0);
    player.size(1_366, 768, 1.0);
    assert_eq!(player.area("#chat").height, 260.0);
    let again = Player::new(1_366, 768, 1.0, kept(&folder));
    assert_eq!(again.area("#chat").height, 260.0);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_bad_file_gives_the_usual_layout() {
    let folder = folder("bad");
    std::fs::create_dir_all(&folder).unwrap();
    for text in ["layout = 3", "[layout]\nchat = -5\nmap = nan\ngrows = 'all'", "[layout]\nchat = 1e30", "[lay"] {
        std::fs::write(folder.join("settings.toml"), text).unwrap();
        let player = Player::new(1_366, 768, 1.0, kept(&folder));
        assert_eq!(player.area("#chat").height, 200.0, "{text}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn files_read_again_keep_the_heights() {
    let mut player = Player::new(1_366, 768, 1.0, None);
    player.pull(-60.0);
    player.stage.reload();
    player.step();
    assert_eq!(player.area("#chat").height, 260.0);
    assert!(!player.stage.interface.is_pulling());
}
