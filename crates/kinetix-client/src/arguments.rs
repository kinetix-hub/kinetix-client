// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result, bail};

use kinetix_assets::{Achievements, Appearances, Catalog, Houses, Proficiencies, QuestNames, Races, WorldMap};
use kinetix_core::Way;

use crate::configuration::Configuration;
use crate::game::Game;
use crate::map::{MapView, Scene};

const HELP: &str = "\
kinetix-client [options]
  --root <folder>       folder with interface/, locales/ and assets/ (default: the one of the program, or this one)
  --language <en|pt>
  --size <1280x720>     size of the window or of the picture
  --scale <1.5>         size of the interface
  --backend <dx12|vulkan|gl>
  --card <name>         part of the name of the graphics card, for who has more than one
  --open <window>       opens it with made up data; can be repeated
  --config <file>       where the server and the pages of the buttons are (default: config/client.toml)
  --data <folder>       what is remembered of the player (default: the folder of the system for it)
  --snapshot <file.png> saves a picture instead of opening the window
  --scene <name>        shows a piece of the map, from assets/scenes
  --things <folder>     files of the game (default: assets/things)
  --sounds <folder>     sounds of the game (default: assets/sounds)
  --tell-sounds         writes each sound that begins
  --look <x,y>          moves the camera of the picture, in pixels of the world
  --second              opens the map in a second window too; Ctrl+Shift+M does the same
  --connect <host:port> enters a server; the session comes in KINETIX_SESSION
  --world <name>        with --connect
  --character <name>    with --connect
  --key <file>          with --connect: public key of the server, from 'openssl rsa -modulus -noout'
  --stay <seconds>      with --connect: how long to stay (default: until the window closes; 10 without one)
  --walk <nesw7913>     with --connect: steps to give, one letter each; numbers as in the keyboard
  --record <file>       with --connect: keeps everything the server sends
  --replay <file>       shows a recorded session again, without a server
  --no-window           with --connect or --replay: only writes what happens
  --tiles <file>        with --no-window: writes the items in sight at the end
  --click <selector>    clicks before the picture; can be repeated
  --point <selector>    rests the pointer there for the picture, to see what explains it
  --watched             another copy of the program keeps what this one writes
  --measure             writes how long things take; with a scene, in a window";

/// What is needed to enter a server.
pub struct Connect {
    pub address: String,
    pub world: String,
    pub character: String,
    pub key: PathBuf,
    pub stay: Option<Duration>,
    pub walk: Vec<Way>,
    pub record: Option<PathBuf>,
}

pub struct Arguments {
    pub root: PathBuf,
    /// The one of the player when it is not given.
    pub language: Option<String>,
    pub size: (u32, u32),
    pub scale: f32,
    pub backends: wgpu::Backends,
    pub card: Option<String>,
    pub windows: Vec<String>,
    pub config: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub snapshot: Option<PathBuf>,
    pub clicks: Vec<String>,
    pub point: Option<String>,
    pub scene: Option<String>,
    pub things: Option<PathBuf>,
    pub sounds: Option<PathBuf>,
    pub tell_sounds: bool,
    pub look: (f32, f32),
    pub second: bool,
    pub measure: bool,
    pub watched: bool,
    pub connect: Option<Connect>,
    pub replay: Option<PathBuf>,
    pub no_window: bool,
    pub tiles: Option<PathBuf>,
}

impl Arguments {
    pub fn read(mut given: impl Iterator<Item = String>) -> Result<Self> {
        let mut arguments = Self {
            root: root(std::env::current_exe().ok().as_deref()),
            language: None,
            size: (1280, 720),
            scale: 1.0,
            backends: wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::METAL | wgpu::Backends::GL,
            card: None,
            windows: Vec::new(),
            config: None,
            data: None,
            snapshot: None,
            clicks: Vec::new(),
            point: None,
            scene: None,
            things: None,
            sounds: None,
            tell_sounds: false,
            look: (0.0, 0.0),
            second: false,
            measure: false,
            watched: false,
            connect: None,
            replay: None,
            no_window: false,
            tiles: None,
        };
        let (mut address, mut world, mut character, mut key) = (None, None, None, None);
        let mut stay = None;
        let (mut walk, mut record) = (Vec::new(), None);
        while let Some(name) = given.next() {
            if name == "--measure" {
                arguments.measure = true;
                continue;
            }
            if name == "--watched" {
                arguments.watched = true;
                continue;
            }
            if name == "--no-window" {
                arguments.no_window = true;
                continue;
            }
            if name == "--second" {
                arguments.second = true;
                continue;
            }
            if name == "--tell-sounds" {
                arguments.tell_sounds = true;
                continue;
            }
            if name == "--help" {
                bail!("{HELP}");
            }
            let value = given.next().with_context(|| format!("'{name}' needs a value\n{HELP}"))?;
            match name.as_str() {
                "--root" => arguments.root = value.into(),
                "--language" => arguments.language = Some(value),
                "--size" => {
                    let (width, height) = value.split_once('x').context("write the size as 1280x720")?;
                    arguments.size = (width.parse()?, height.parse()?);
                    if !(1..=8192).contains(&arguments.size.0) || !(1..=8192).contains(&arguments.size.1) {
                        bail!("the size must be between 1 and 8192");
                    }
                }
                "--scale" => arguments.scale = value.parse()?,
                "--backend" => {
                    arguments.backends = match value.as_str() {
                        "dx12" => wgpu::Backends::DX12,
                        "vulkan" => wgpu::Backends::VULKAN,
                        "gl" => wgpu::Backends::GL,
                        _ => bail!("unknown backend '{value}'\n{HELP}"),
                    }
                }
                "--card" => arguments.card = Some(value),
                "--open" => arguments.windows.push(value),
                "--config" => arguments.config = Some(value.into()),
                "--data" => arguments.data = Some(value.into()),
                "--snapshot" => arguments.snapshot = Some(value.into()),
                "--scene" => arguments.scene = Some(value),
                "--things" => arguments.things = Some(value.into()),
                "--sounds" => arguments.sounds = Some(value.into()),
                "--look" => {
                    let (x, y) = value.split_once(',').context("write where to look as 10.5,-3")?;
                    arguments.look = (x.parse()?, y.parse()?);
                }
                "--connect" => address = Some(value),
                "--world" => world = Some(value),
                "--character" => character = Some(value),
                "--key" => key = Some(value),
                "--walk" => walk = value.chars().map(step).collect::<Result<_>>()?,
                "--record" => record = Some(value.into()),
                "--replay" => arguments.replay = Some(value.into()),
                "--tiles" => arguments.tiles = Some(value.into()),
                "--stay" => stay = Some(Duration::from_secs(value.parse()?)),
                "--point" => arguments.point = Some(value),
                "--click" => arguments.clicks.push(value),
                _ => bail!("unknown option '{name}'\n{HELP}"),
            }
        }
        if let Some(address) = address {
            arguments.connect = Some(Connect {
                address,
                world: world.context("--connect needs --world")?,
                character: character.context("--connect needs --character")?,
                key: key.context("--connect needs --key")?.into(),
                stay,
                walk,
                record,
            });
        }
        Ok(arguments)
    }

    /// Whether the player enters by the windows, and not by one of the options.
    pub fn logs_in(&self) -> bool {
        self.connect.is_none()
            && self.replay.is_none()
            && self.scene.is_none()
            && self.snapshot.is_none()
            && self.windows.is_empty()
            && !self.measure
    }

    /// Whether nobody plays, and the windows are only seen. A player never sees what was made up.
    pub fn is_made_up(&self) -> bool {
        self.connect.is_none() && self.replay.is_none() && !self.logs_in()
    }

    /// Where the server is, and the pages of the buttons.
    pub fn open_configuration(&self) -> Result<Configuration> {
        Configuration::open(&self.config.clone().unwrap_or_else(|| self.root.join("config/client.toml")))
    }

    /// The files of the game, a view of the map and a game that did not begin.
    pub fn open_game(&self) -> Result<(MapView, Game)> {
        let catalog = Catalog::open(&self.things())?;
        let appearances = Rc::new(Appearances::open(&catalog)?);
        let races = Races::open(&catalog).unwrap_or_else(|error| {
            eprintln!("the creatures have no names: {error}");
            Races::default()
        });
        let achievements = Achievements::open(&catalog).unwrap_or_else(|error| {
            eprintln!("the achievements have no names: {error}");
            Achievements::default()
        });
        let world = WorldMap::open(&catalog).unwrap_or_else(|error| {
            eprintln!("the map of the world is not seen: {error}");
            WorldMap::default()
        });
        let houses = Houses::open(&catalog).unwrap_or_else(|error| {
            eprintln!("the houses are not known: {error}");
            Houses::default()
        });
        let proficiencies = Proficiencies::open(&catalog).unwrap_or_else(|error| {
            eprintln!("what the weapons teach is not known: {error}");
            Proficiencies::default()
        });
        let quests = QuestNames::open(&catalog).unwrap_or_else(|error| {
            eprintln!("the quests have no names: {error}");
            QuestNames::default()
        });
        let blueprints = catalog.blueprints();
        let mut view = MapView::open(catalog, appearances.clone())?;
        view.open_mark(&self.root.join("assets/images"));
        let mut game = Game::new(appearances);
        (game.races, game.achievements, game.world) = (races, achievements, Arc::new(world));
        (game.houses, game.blueprints, game.proficiencies) = (houses, blueprints, proficiencies);
        game.quests = quests;
        Ok((view, game))
    }

    /// The piece of the map that was asked for, if any.
    pub fn open_scene(&self) -> Result<Option<Scene>> {
        let path = |scene| self.root.join("assets/scenes").join(format!("{scene}.txt"));
        self.scene.as_ref().map(|scene| Scene::open(&path(scene))).transpose()
    }

    /// The folder with the files of the game.
    fn things(&self) -> PathBuf {
        self.things.clone().unwrap_or_else(|| self.root.join("assets/things"))
    }

    /// The folder with the sounds of the game.
    pub fn sounds(&self) -> PathBuf {
        self.sounds.clone().unwrap_or_else(|| self.root.join("assets/sounds"))
    }
}

/// An installed client has its files beside it, whatever the folder that it is opened from.
fn root(program: Option<&Path>) -> PathBuf {
    let folder = program.and_then(Path::parent).filter(|folder| folder.join("interface").is_dir());
    folder.unwrap_or(Path::new(".")).to_owned()
}

fn step(letter: char) -> Result<Way> {
    Ok(match letter {
        'n' => Way::North,
        'e' => Way::East,
        's' => Way::South,
        'w' => Way::West,
        '9' => Way::NorthEast,
        '3' => Way::SouthEast,
        '1' => Way::SouthWest,
        '7' => Way::NorthWest,
        other => bail!("--walk does not know '{other}'"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_beside_the_program_are_used_before_the_ones_of_this_folder() {
        let project = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        assert_eq!(root(Some(&project.join("Kinetix.exe"))), project);
        assert_eq!(root(Some(&project.join("target/release/kinetix-client.exe"))), Path::new("."));
        assert_eq!(root(None), Path::new("."));
    }

    #[test]
    fn who_plays_never_sees_what_was_made_up() {
        let made_up = |given: &str| Arguments::read(given.split_whitespace().map(str::to_owned)).unwrap().is_made_up();
        for plays in [
            "",
            "--language pt",
            "--replay a.kxs",
            "--replay a.kxs --open skills",
            "--connect localhost:7172 --world Kinetix --character Ana --key key.txt",
        ] {
            assert!(!made_up(plays), "{plays}");
        }
        assert!(made_up("--open skills") && made_up("--snapshot a.png"));
    }
}
