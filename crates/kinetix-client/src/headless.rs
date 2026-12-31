// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Plays a session without a window and tells what happens, to prove the connection and to find mistakes.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use kinetix_protocol::Message;
use kinetix_state::Thing;

use crate::arguments::Connect;
use crate::game::Game;
use crate::session::Session;

const STAY: Duration = Duration::from_secs(10);
/// How long the server has to let the character go.
const FAREWELL: Duration = Duration::from_secs(10);
const LOOK: Duration = Duration::from_millis(5);

/// How many of each code came that no part of the client uses.
type Codes = BTreeMap<u8, u32>;

pub fn run(connect: &Connect, game: Game, tiles: Option<&Path>) -> Result<()> {
    let mut codes = Codes::new();
    let mut session = Session::enter(connect, game, || {})?;
    let end = Instant::now() + connect.stay.unwrap_or(STAY);
    let mut left = false;
    loop {
        let progress = session.update(|message| tell(message, &mut codes));
        if let Some(ended) = progress.ended {
            report(&session, &codes);
            println!("ended: {ended}");
            save_tiles(&session, tiles)?;
            if session.game.state.has_ended() {
                return Ok(());
            }
            bail!(ended);
        }
        if !left && Instant::now() >= end {
            left = session.leave();
        }
        if Instant::now() > end + FAREWELL {
            bail!("the server did not let the character go");
        }
        std::thread::sleep(LOOK);
    }
}

/// Reads a recorded session at once.
pub fn replay(path: &Path, game: Game, tiles: Option<&Path>) -> Result<()> {
    let mut codes = Codes::new();
    let mut session = Session::replay(path, game)?;
    let ended = session.finish(|message, _| tell(message, &mut codes));
    report(&session, &codes);
    println!("ended: {ended}");
    save_tiles(&session, tiles)
}

fn tell(message: &Message, codes: &mut Codes) {
    match message {
        Message::Map { center, tiles } => {
            let things: usize = tiles.iter().map(|tile| tile.things.len()).sum();
            println!("map around {center:?}: {} tiles, {things} things", tiles.len());
        }
        Message::Text { mode, text, .. } => println!("text {mode}: {text}"),
        Message::Speech(speech) => println!("{} says: {}", speech.who, speech.text),
        Message::Player(player) => println!(
            "health {}/{}, mana {}/{}, shield {:?}, level {}, experience {}",
            player.health,
            player.most_health,
            player.mana,
            player.most_mana,
            player.mana_shield,
            player.level,
            player.experience
        ),
        Message::Skills(skills) => {
            println!("magic {}, others {:?}", skills.magic.level, skills.others.map(|skill| skill.level));
        }
        Message::Conditions { marks, taint } => println!("conditions {marks:#x}, taint {taint}"),
        Message::Edge { center, .. } => println!("went to {} {} {}", center.x, center.y, center.z),
        Message::StepRefused(direction) => println!("could not go {direction:?}"),
        Message::Ended(_) => println!("the server let the character go"),
        Message::Later(code) => *codes.entry(*code).or_default() += 1,
        _ => {}
    }
}

fn report(session: &Session, codes: &Codes) {
    let (state, map) = (&session.game.state, session.game.state.map());
    println!("at {:?}, {} mismatches", map.center().unwrap_or_default(), session.game.mismatches);
    let things: usize = map.tiles().map(|(_, things)| things.len()).sum();
    println!("{} tiles with {things} things in sight", map.tiles().count());
    for (_, creature) in state.creatures().iter() {
        println!("knows {}, health {}%, at {:?}", creature.name, creature.health, creature.at);
    }
    let codes: Vec<_> = codes.iter().map(|(code, count)| format!("{code:02x}: {count}")).collect();
    println!("read but not used yet: {}", codes.join(", "));
    let (packages, bytes, time) = (session.packages, session.bytes, session.age().as_secs_f64());
    println!("{}", session.pace);
    println!("{packages} packages, {bytes} bytes in {time:.4} s");
}

/// Writes the items in sight, one tile in each line, to compare with another session.
fn save_tiles(session: &Session, path: Option<&Path>) -> Result<()> {
    let Some(path) = path else {
        return Ok(());
    };
    let mut text = String::new();
    for (at, things) in session.game.state.map().tiles() {
        text += &format!("{} {} {}:", at.x, at.y, at.z);
        for thing in things {
            if let Thing::Item(item) = thing {
                text += &format!(" {}", item.id);
            }
        }
        text.push('\n');
    }
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}
