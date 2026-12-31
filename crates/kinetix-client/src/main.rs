// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Kinetix client. For now it shows the map that a server tells about; the windows have made up data.

mod account;
mod arguments;
mod game;
mod headless;
mod keys;
mod map;
mod measure;
mod session;
mod settings;
mod split;
mod stage;
mod talk;
mod typing;
mod walks;
mod window;

use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use kinetix_render::Gpu;

use arguments::Arguments;
use map::Land;
use session::Session;
use split::Split;
use stage::Stage;
use talk::Talk;

fn main() -> Result<()> {
    let arguments = Arguments::read(std::env::args().skip(1))?;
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

/// Saves a picture of the window. From a recording, it is of its last moment.
fn snapshot(arguments: &Arguments, path: &Path) -> Result<()> {
    let mut stage = Stage::open(arguments)?;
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
        stage.paint(|_, _, _| {});
        stage.point(selector).with_context(|| format!("nothing matches '{selector}'"))?;
    }
    let mut map = None;
    let mut talk = None;
    let scene = arguments.open_scene()?;
    if scene.is_some() || arguments.replay.is_some() {
        let (mut view, game) = arguments.open_game()?;
        view.look_at(arguments.look.0, arguments.look.1);
        let land: Box<dyn Land> = match (scene, &arguments.replay) {
            (None, Some(recording)) => {
                let mut session = Session::replay(recording, game)?;
                let mut talked = Talk::new(&mut stage);
                Split::new(None).open(&mut stage);
                Talk::open(&mut stage);
                let (start, mut last) = (Instant::now(), Duration::ZERO);
                session.finish(|message, at| {
                    talked.hear(message, start + at, &stage.interface);
                    last = at;
                });
                talked.show(start + last, &mut stage);
                talk = Some(talked);
                Box::new(session.game)
            }
            (Some(scene), _) => Box::new(scene),
            (None, None) => Box::new(game),
        };
        view.finish_loading(&*land);
        println!("{} sprites drawn, {} on the card", view.world.len(), view.world.sprites.len());
        map = Some(view);
    }
    stage.update();
    Split::new(None).update(Instant::now(), &mut stage);
    stage.update();
    let place = stage.map_place();
    stage.paint(|list, fonts, interface| {
        if let (Some(talk), Some(view)) = (&mut talk, &map) {
            talk.paint(list, fonts, interface, view, place);
        }
    });
    let world = map.as_mut().map(|map| (&mut map.world, place));
    gpu.snapshot(stage.frame(world), width, height)?.save(path)?;
    stage.interface.problems().for_each(|problem| eprintln!("{problem}"));
    println!("{}x{} on {}", width, height, gpu.description());
    Ok(())
}
