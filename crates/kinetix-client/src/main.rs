// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Kinetix client.

#![cfg_attr(feature = "packaged", windows_subsystem = "windows")]

mod account;
mod action_bars;
mod addons;
mod analysers;
mod arguments;
mod atlas;
mod barter;
mod base64;
mod battle;
mod books;
mod bot;
mod button_bar;
mod character;
mod clock;
mod configuration;
mod containers;
mod crash;
mod cyclopedia;
mod death;
mod dragon;
mod effects;
mod fight;
mod forge;
mod game;
mod guard;
mod guild;
mod hands;
mod headless;
mod highscores;
mod hotkeys;
mod imbuing;
mod inspect;
mod inventory;
mod keys;
mod language;
mod layouts;
mod lobby;
mod locker;
mod loot;
mod map;
mod market;
mod measure;
mod minimap;
mod npc;
mod options;
mod overhead;
mod panels;
mod paper;
mod party;
mod pictures;
mod podium;
mod prey;
mod prices;
mod proficiency;
mod pvp;
mod quests;
mod rewards;
mod session;
mod settings;
mod social;
mod soulseals;
mod sound;
mod spell_list;
mod split;
mod stage;
mod stash;
mod store;
mod talk;
mod tasks;
mod trades;
mod typing;
mod update;
mod vips;
mod walks;
mod wardrobe;
mod wares;
mod wheel;
mod window;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use kinetix_render::Gpu;

use action_bars::ActionBars;
use arguments::Arguments;
use battle::Battle;
use button_bar::ButtonBar;
use containers::Containers;
use hands::{Hands, Reach};
use inventory::Inventory;
use layouts::Layouts;
use map::{Land, Scene};
use minimap::Minimap;
use options::Options;
use overhead::Overhead;
use session::Session;
use settings::Kept;
use split::Split;
use stage::Stage;
use talk::Talk;

fn main() -> Result<()> {
    let arguments = Arguments::read(std::env::args().skip(1))?;
    if guard::is_needed(&arguments)
        && let Some(ended) = guard::run(&arguments)
    {
        return ended;
    }
    if arguments.no_window {
        let (_, game) = arguments.open_game()?;
        let tiles = arguments.tiles.as_deref();
        return match (&arguments.connect, &arguments.replay) {
            (Some(connect), _) => headless::run(connect, game, tiles),
            (None, Some(recording)) => headless::replay(recording, game, tiles),
            (None, None) => bail!("--no-window needs --connect or --replay"),
        };
    }
    let has_map = arguments.scene.is_some() || arguments.replay.is_some() || arguments.connect.is_some();
    if arguments.measure && !has_map {
        return measure::run(&arguments);
    }
    match &arguments.snapshot {
        Some(path) => snapshot(&arguments, path),
        None => window::run(arguments),
    }
}

/// A picture is saved even if some item is still missing.
const LONGEST_LOADING: Duration = Duration::from_secs(5);

/// Saves a picture of the window. From a recording, it is of its last moment.
fn snapshot(arguments: &Arguments, path: &Path) -> Result<()> {
    let mut stage = Stage::open(arguments)?;
    let kept = arguments.data.clone().map(|folder| Kept::open(Some(folder)));
    stage.open_addons(kept.clone());
    Options::open(kept, &mut stage);
    let (mut gpu, _) = Gpu::new(arguments.backends, arguments.card.as_deref(), None)?;
    let (width, height) = arguments.size;
    stage.set_view(width, height, arguments.scale);
    stage.update();
    for selector in &arguments.clicks {
        stage.click(selector).with_context(|| format!("nothing matches '{selector}'"))?;
        stage.update();
    }
    if let Some(selector) = &arguments.point {
        // What was cut is only known after it is painted.
        stage.paint(|_| {});
        stage.point(selector).with_context(|| format!("nothing matches '{selector}'"))?;
    }
    let mut map = None;
    let mut talk = None;
    let mut played = None;
    let scene = arguments.open_scene()?;
    if scene.is_some() || arguments.replay.is_some() {
        let (mut view, game) = arguments.open_game()?;
        view.look_at(arguments.look.0, arguments.look.1);
        view.follow(&stage.choices);
        stage.see_things(view.pictures()?);
        let empty = Scene::default();
        let land: &dyn Land = match (&scene, &arguments.replay) {
            (None, Some(recording)) => {
                let mut session = Session::replay(recording, game)?;
                let mut talked = Talk::new(&mut stage);
                talked.follow(stage.choices.log, stage.choices.over_map);
                let layouts = Layouts::default();
                Split::default().open(&mut stage, &layouts);
                let mut action_bars = ActionBars::new(spell_list::open_spells(&arguments.root));
                action_bars.open(&mut stage, &layouts);
                Talk::open(&mut stage);
                let mut minimap = Minimap::new(None, Arc::new(|| {}));
                minimap.open(&mut stage);
                let mut inventory = Inventory::default();
                inventory.open(&mut stage, &layouts);
                let mut button_bar = ButtonBar::default();
                button_bar.open(&mut stage, &layouts);
                let (start, mut last) = (Instant::now(), Duration::ZERO);
                session.finish(|message, at| {
                    talked.hear(message, start + at, &stage.interface);
                    action_bars.hear(message, start + at);
                    last = at;
                });
                talked.show(start + last, &mut stage);
                talk = Some(talked);
                let game = &session.game;
                minimap.look(&game.state, &game.appearances);
                minimap.update(start + last, game, &mut stage, &layouts);
                inventory.update(start + last, &game.state, &game.appearances, &mut stage, &layouts);
                let mut containers = Containers::default();
                containers.open(&mut stage, &layouts);
                containers.update(&game.state, &game.appearances, &mut stage, &layouts);
                let mut battle = Battle::default();
                battle.open(&mut stage, &layouts);
                battle.update(&game.state, &game.fight, game.now(), &mut stage, &layouts);
                button_bar.update(&battle, &mut stage, &layouts);
                // The bars have as many buttons as fit beside the map as it will be.
                stage.update();
                Split::default().update(Instant::now(), &mut stage, &layouts);
                stage.update();
                let reach = Reach {
                    view: &view,
                    state: &game.state,
                    files: &game.appearances,
                    fight: &game.fight,
                    room: stage.map_place(),
                };
                action_bars.update(Instant::now(), &reach, &mut Hands::default(), &mut stage, &layouts);
                played.insert(session.game)
            }
            (Some(scene), _) => scene,
            (None, None) => &empty,
        };
        view.finish_loading(land);
        println!("{} sprites drawn, {} on the card", view.world.len(), view.world.sprites.len());
        map = Some(view);
    } else if arguments.things.is_some() {
        stage.see_things(arguments.open_game()?.0.pictures()?);
    }
    stage.update();
    Split::default().update(Instant::now(), &mut stage, &Layouts::default());
    stage.update();
    let place = stage.map_place();
    // The items come from another thread.
    let start = Instant::now();
    while start.elapsed() < LONGEST_LOADING {
        stage.paint(|_| {});
        if stage.pictures.as_ref().is_none_or(|pictures| !pictures.is_loading()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let choices = stage.choices.clone();
    stage.paint(|mut over| {
        if let (Some(game), Some(view)) = (&played, &map) {
            Overhead::new(choices.marks).paint(&mut over, &view.spots, place, &game.state, Instant::now());
        }
        if let (Some(talk), Some(view)) = (&mut talk, &map) {
            talk.paint(&mut over, view, place);
        }
    });
    let world = map.as_mut().map(|map| (&mut map.world, place));
    gpu.snapshot(stage.frame(world), width, height)?.save(path)?;
    stage.interface.problems().for_each(|problem| eprintln!("{problem}"));
    println!("{}x{} on {}", width, height, gpu.description());
    Ok(())
}
