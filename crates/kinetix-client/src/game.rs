// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! One game: what the server told until now, and the files that explain it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use kinetix_assets::{Achievements, Appearances, Flags, Houses, Proficiencies, QuestNames, Races, WorldMap};
use kinetix_core::{Position, Way};
use kinetix_protocol::{Message, MessageError, Reader};
use kinetix_state::{State, Thing};

use crate::effects::Effects;
use crate::fight::Fight;
use crate::map::MOST_ELEVATION;
use crate::walks::{Shown, Walks, step_time};

/// How many times longer than a straight step: the character waits after it.
const DIAGONAL: u64 = 3;
/// ASSUMED(15.40): counted by players, the same as our server.
const OTHER_FLOOR: u64 = 2;

/// What happened to the character of the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Own {
    /// No way when it was not a common step.
    Stepped {
        way: Option<Way>,
        takes: u64,
    },
    Refused,
}

pub struct Game {
    pub appearances: Rc<Appearances>,
    pub races: Races,
    pub achievements: Achievements,
    pub houses: Houses,
    /// What teams are made for, besides the bosses and the places of the map.
    pub quests: QuestNames,
    /// What each weapon teaches.
    pub proficiencies: Proficiencies,
    /// The file with what is built in the houses, which is only read when one of them is seen.
    pub blueprints: Option<PathBuf>,
    pub world: Arc<WorldMap>,
    pub state: State,
    pub fight: Fight,
    pub effects: Effects,
    /// Times the server talked about something that is not here.
    pub mismatches: u32,
    reader: Reader,
    start: Instant,
    walks: Walks,
    /// Who is between two tiles in this frame.
    pub walking: HashMap<u32, Shown>,
    /// The same, by the tile they are drawn with.
    pub walking_at: Vec<(Position, u32)>,
}

impl Game {
    pub fn new(appearances: Rc<Appearances>) -> Self {
        Self {
            appearances,
            races: Races::default(),
            achievements: Achievements::default(),
            houses: Houses::default(),
            quests: QuestNames::default(),
            proficiencies: Proficiencies::default(),
            blueprints: None,
            world: Arc::default(),
            state: State::default(),
            fight: Fight::default(),
            effects: Effects::default(),
            mismatches: 0,
            reader: Reader::default(),
            start: Instant::now(),
            walks: Walks::default(),
            walking: HashMap::new(),
            walking_at: Vec::new(),
        }
    }

    /// Milliseconds since it began.
    pub fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    pub fn moment(&self, milliseconds: u64) -> Instant {
        self.start + std::time::Duration::from_millis(milliseconds)
    }

    /// The number of the player.
    pub fn own(&self) -> Option<u32> {
        self.state.greeting().map(|greeting| greeting.player)
    }

    /// Finds where everyone who walks is now, for a frame.
    pub fn settle(&mut self) {
        let now = self.now();
        self.walking.clear();
        self.walking.extend(self.walks.shown(now));
        // Who the server took away in the middle of a step is not where the step goes.
        let creatures = self.state.creatures();
        self.walking.retain(|id, shown| {
            let at = creatures.get(*id).and_then(|creature| creature.at);
            at.is_some_and(|at| at == shown.to || Way::between(shown.to, at).is_some())
        });
        self.walking_at.clear();
        self.walking_at.extend(self.walking.iter().map(|(id, shown)| (shown.tile, *id)));
        self.walking_at.sort_unstable();
        self.effects.settle(now);
    }

    /// Keeps what came in a package, and shows each message to who asks. After an error the session cannot go on.
    pub fn receive(
        &mut self,
        package: &[u8],
        own: &mut Vec<Own>,
        mut each: impl FnMut(&Message),
    ) -> Result<(), MessageError> {
        let now = self.now();
        let files = self.appearances.clone();
        let types = |id| files.object(id).map(|object| object.parts);
        let is_below = |id| files.object(id).is_some_and(|object| object.flags.has(Flags::BELOW_CREATURES));
        let mut reader = std::mem::take(&mut self.reader);
        for message in reader.read(package, &types) {
            let message = message?;
            let mover = match &message {
                Message::Moved { from, to } => self.state.creature_in(*from).map(|(id, from)| (id, from, *to)),
                _ => None,
            };
            if let Err(mismatch) = self.state.apply(&message, &is_below) {
                self.mismatches += 1;
                eprintln!("mismatch: {mismatch}");
            }
            match (&message, mover) {
                (_, Some((id, from, to))) => own.extend(self.step(id, from, to, now)),
                (Message::StepRefused(_), _) => own.push(Own::Refused),
                (Message::Map { .. }, _) => self.walks.stop_all(),
                _ => {}
            }
            self.fight.hear(&message, now);
            let state = &self.state;
            self.effects.hear(&message, now, &files, |at| raised(state, &files, at));
            each(&message);
        }
        self.reader = reader;
        Ok(())
    }

    fn step(&mut self, id: u32, from: Position, to: Position, now: u64) -> Option<Own> {
        let greeting = self.state.greeting()?;
        let ground = self.state.map().things(to).iter().find_map(|thing| match thing {
            Thing::Item(item) => self.appearances.object(item.id).filter(|object| object.flags.has(Flags::GROUND)),
            Thing::Creature(_) => None,
        });
        let speed = self.state.creatures().get(id)?.speed;
        let takes = step_time(greeting, speed, ground.map_or(0, |ground| ground.slowness));
        // ASSUMED(15.40): as in the OTClient, a diagonal slides as fast as a straight step, and then it waits.
        self.walks.begin(id, from, to, now, takes);
        let way = Way::between(from, to);
        let times = match way {
            Some(way) if way.is_diagonal() => DIAGONAL,
            Some(_) => 1,
            None => OTHER_FLOOR,
        };
        (id == greeting.player).then_some(Own::Stepped { way, takes: takes * times })
    }
}

/// Pixels that what is on a tile is raised by what is below it.
fn raised(state: &State, files: &Appearances, at: Position) -> i32 {
    let elevation = |thing: &Thing| match thing {
        Thing::Item(item) => files.object(item.id).map_or(0, |object| object.elevation.into()),
        Thing::Creature(_) => 0,
    };
    state.map().things(at).iter().map(elevation).sum::<i32>().min(MOST_ELEVATION)
}
