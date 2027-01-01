// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A game that goes on: from a server, or from a recording at the pace it happened.

use std::collections::VecDeque;
use std::fmt;
use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use kinetix_actions::{Asker, Queue};
use kinetix_core::{Direction, Way};
use kinetix_net::{Ended, Event, Link, Target};
use kinetix_protocol::{LoginRequest, Message, Order, Recorder, Recording, ServerKey};
use kinetix_script::GameCommand;

use crate::arguments::Connect;
use crate::game::{Game, Own};

/// The session comes from here and not from an option, because other programs can see the options.
const SESSION: &str = "KINETIX_SESSION";
const BETWEEN_STEPS: Duration = Duration::from_millis(700);
/// The bot looks many times in a second.
const MOST_BY_HAND: usize = 16;
/// Packages used at once, so that the window answers even when a lot comes.
const MOST_AT_ONCE: usize = 64;

enum Source {
    Server(Link),
    /// Moments, in milliseconds from the start, and what came in each.
    Recording(VecDeque<(u32, Vec<u8>)>),
    Over,
}

/// Why a session is over.
#[derive(Debug)]
pub enum Over {
    Link(Ended),
    /// Something came that was not understood.
    Unread(String),
}

impl fmt::Display for Over {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Link(ended) => ended.fmt(out),
            Self::Unread(reason) => reason.fmt(out),
        }
    }
}

pub struct Session {
    pub game: Game,
    actions: Queue,
    source: Source,
    recorder: Option<Recorder<File>>,
    start: Instant,
    /// Steps asked for by an option.
    steps: VecDeque<Way>,
    next_step: Instant,
    /// What the player did and the bot does too, until it looks.
    by_hand: Vec<Order>,
    /// When to leave, if it was asked for.
    leave_at: Option<Instant>,
    pub packages: u32,
    pub bytes: usize,
    pub pace: Pace,
}

/// How even the walk of the player is.
#[derive(Default)]
pub struct Pace {
    steps: u32,
    ends: u64,
    /// Steps that went on from another, and the milliseconds the character stood still before each.
    pauses: Vec<u64>,
}

impl Pace {
    /// A longer pause is a player who stopped.
    const LONGEST: u64 = 300;
    const MOST: usize = 10_000;

    fn stepped(&mut self, now: u64, takes: u64) {
        let pause = now.saturating_sub(self.ends);
        if self.steps > 0 && pause < Self::LONGEST && self.pauses.len() < Self::MOST {
            self.pauses.push(pause);
        }
        self.steps += 1;
        self.ends = now.max(self.ends) + takes;
    }
}

impl fmt::Display for Pace {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut pauses = self.pauses.clone();
        pauses.sort_unstable();
        let middle = pauses.get(pauses.len() / 2).copied().unwrap_or_default();
        let longest = pauses.last().copied().unwrap_or_default();
        write!(
            out,
            "{} steps, {} in a row, pause before them {middle} ms, longest {longest} ms",
            self.steps,
            pauses.len()
        )
    }
}

/// What happened since the last time.
#[derive(Default)]
pub struct Progress {
    pub changed: bool,
    /// Why the session is over, the one time it ends.
    pub ended: Option<Over>,
    /// When to look again even if nothing comes.
    pub next: Option<Instant>,
}

impl Session {
    /// Enters a server. `wake` is called, from another thread, when there is something to look at.
    pub fn enter(connect: &Connect, game: Game, wake: impl Fn() + Send + Sync + 'static) -> Result<Self> {
        let session =
            std::env::var(SESSION).with_context(|| format!("{SESSION} must have the session of the login"))?;
        let key =
            std::fs::read_to_string(&connect.key).with_context(|| format!("reading {}", connect.key.display()))?;
        let create = |path: &Path| -> Result<_> {
            Ok(Recorder::new(File::create(path).with_context(|| format!("creating {}", path.display()))?)?)
        };
        let recorder = connect.record.as_deref().map(create).transpose()?;
        let key = ServerKey::from_hex(&key)?;
        let target = Target { address: connect.address.clone(), world: connect.world.clone(), key };
        // ASSUMED(15.40): our server does not look at which files the client has.
        let request = LoginRequest { session, character: connect.character.clone(), assets: String::new() };
        let mut new = Self::join(target, request, game, wake)?;
        new.recorder = recorder;
        new.steps = connect.walk.iter().copied().collect();
        new.leave_at = connect.stay.map(|stay| new.start + stay);
        Ok(new)
    }

    /// Enters with what the site gave.
    pub fn join(
        target: Target,
        request: LoginRequest,
        game: Game,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self> {
        Ok(Self::new(game, Source::Server(Link::open(target, request, wake)?)))
    }

    pub fn replay(path: &Path, game: Game) -> Result<Self> {
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let recording = Recording::new(&bytes).context("this is not a recording of this version")?;
        let packages = recording.map(|recorded| (recorded.at, recorded.messages.to_vec())).collect();
        Ok(Self::new(game, Source::Recording(packages)))
    }

    fn new(game: Game, source: Source) -> Self {
        let start = Instant::now();
        Self {
            game,
            actions: Queue::default(),
            source,
            recorder: None,
            start,
            steps: VecDeque::new(),
            next_step: start + 2 * BETWEEN_STEPS,
            by_hand: Vec::new(),
            leave_at: None,
            packages: 0,
            bytes: 0,
            pace: Pace::default(),
        }
    }

    /// Time since it began.
    pub fn age(&self) -> Duration {
        self.start.elapsed()
    }

    /// Uses what has come, without waiting for more.
    pub fn update(&mut self, mut each: impl FnMut(&Message)) -> Progress {
        let mut progress = Progress::default();
        for _ in 0..MOST_AT_ONCE {
            let Some(event) = self.next(self.age()) else {
                progress.next = self.wake_at();
                return progress;
            };
            if let Err(ended) = self.take(event, &mut each) {
                self.source = Source::Over;
                progress.ended = Some(ended);
                return progress;
            }
            progress.changed = true;
        }
        progress.next = Some(Instant::now());
        progress
    }

    /// Uses the whole of a recording at once.
    pub fn finish(&mut self, mut each: impl FnMut(&Message, Duration)) -> String {
        let mut at = Duration::ZERO;
        loop {
            if let Source::Recording(packages) = &self.source
                && let Some((next, _)) = packages.front()
            {
                at = Duration::from_millis((*next).into());
            }
            let Some(event) = self.next(Duration::MAX) else { break };
            if let Err(ended) = self.take(event, |message| each(message, at)) {
                self.source = Source::Over;
                return ended.to_string();
            }
        }
        "nothing else came".into()
    }

    /// Asks the server to let the character go. False when there is nobody to ask.
    pub fn leave(&mut self) -> bool {
        self.leave_at = None;
        self.steps.clear();
        self.actions.release_all();
        self.ask(Order::Leave)
    }

    /// Asks the server for something. False when it cannot be asked now.
    pub fn ask(&mut self, order: Order) -> bool {
        let is_of_bot = matches!(
            order,
            Order::Cast { .. }
                | Order::Use { .. }
                | Order::UseOn { .. }
                | Order::UseWith(..)
                | Order::Path(_)
                | Order::Loot { .. }
        );
        if is_of_bot {
            self.did_by_hand(order.clone());
        }
        self.ask_as(Asker::Player, order)
    }

    fn did_by_hand(&mut self, order: Order) {
        if self.by_hand.len() < MOST_BY_HAND {
            self.by_hand.push(order);
        }
    }

    pub fn take_by_hand(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.by_hand)
    }

    /// The bot asks for something: the player goes before it, and it has less room.
    pub fn ask_by_itself(&mut self, order: Order) -> bool {
        self.ask_as(Asker::Program, order)
    }

    fn ask_as(&mut self, asker: Asker, order: Order) -> bool {
        let order = self.game.fight.numbered(order);
        let is_asked = self.is_on() && self.actions.ask(asker, order.clone(), self.game.now());
        if is_asked {
            self.game.fight.asked(&order);
            self.game.state.asked(&order);
        }
        is_asked
    }

    /// A key to walk went down.
    pub fn press(&mut self, way: Way) {
        if self.is_on() {
            self.did_by_hand(Order::Step(way));
            self.actions.press(way, self.game.now());
        }
    }

    pub fn release(&mut self, way: Way) {
        self.actions.release(way);
    }

    /// The keys are no longer for the game.
    pub fn release_all(&mut self) {
        self.actions.release_all();
    }

    /// How long a key is down before the character goes on.
    pub fn hold_for(&mut self, milliseconds: u32) {
        self.actions.hold_for(milliseconds.into());
    }

    /// The player walks by hand, and chose that who attacks then stops going after the other.
    pub fn stop_chase(&mut self) {
        let fight = &self.game.fight;
        let order = fight.attacked().and_then(|_| fight.order_of(GameCommand::Chase(false), &self.game.state));
        if let Some(order) = order {
            self.ask(order);
        }
    }

    pub fn turn(&mut self, direction: Direction) {
        self.ask(Order::Turn(direction));
    }

    /// Whether there is a server to do what is asked.
    fn is_on(&self) -> bool {
        matches!(self.source, Source::Server(_))
    }

    fn next(&mut self, age: Duration) -> Option<Event> {
        match &mut self.source {
            Source::Server(link) => {
                let now = Instant::now();
                if self.next_step <= now
                    && let Some(step) = self.steps.pop_front()
                {
                    self.next_step += BETWEEN_STEPS;
                    self.actions.press(step, self.game.now());
                    self.actions.release(step);
                }
                if self.leave_at.is_some_and(|at| at <= now) {
                    self.leave_at = None;
                    self.actions.ask(Asker::Player, Order::Leave, self.game.now());
                }
                while let Some(order) = self.actions.next(self.game.now()) {
                    // When it does not go, the connection is over and the reason comes as an event.
                    link.send(order.write());
                }
                link.next()
            }
            Source::Recording(packages) => match packages.front() {
                Some((at, _)) if Duration::from_millis((*at).into()) > age => None,
                Some(_) => packages.pop_front().map(|(_, package)| Event::Messages(package)),
                None => Some(Event::Ended(Ended::Closed)),
            },
            Source::Over => None,
        }
    }

    fn wake_at(&self) -> Option<Instant> {
        match &self.source {
            Source::Server(_) => {
                let step = self.steps.front().map(|_| self.next_step);
                let action = self.actions.wake_at(self.game.now()).map(|at| self.game.moment(at));
                [self.leave_at, step, action].into_iter().flatten().min()
            }
            Source::Recording(packages) => {
                packages.front().map(|(at, _)| self.start + Duration::from_millis((*at).into()))
            }
            Source::Over => None,
        }
    }

    /// `Err` has why the session is over.
    fn take(&mut self, event: Event, each: impl FnMut(&Message)) -> Result<(), Over> {
        match event {
            Event::Entered(greeting) => {
                println!("entered in {:.1} ms: {greeting:?}", self.age().as_secs_f64() * 1000.0);
                Ok(())
            }
            Event::Messages(package) => {
                self.packages += 1;
                self.bytes += package.len();
                if let Some(recorder) = &mut self.recorder
                    && let Err(error) = recorder.add(self.start.elapsed().as_millis() as u32, &package)
                {
                    eprintln!("the recording stopped: {error}");
                    self.recorder = None;
                }
                let mut own = Vec::new();
                let read = self.game.receive(&package, &mut own, each);
                let now = self.game.now();
                for own in own {
                    match own {
                        Own::Stepped { way, takes } => {
                            self.actions.stepped(way, now, takes);
                            self.pace.stepped(now, takes);
                        }
                        Own::Refused => self.actions.refused(now),
                    }
                }
                read.map_err(|error| Over::Unread(error.to_string()))
            }
            Event::Ended(ended) => Err(Over::Link(ended)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use kinetix_assets::Appearances;

    use super::*;

    fn session(packages: &[(u32, &[u8])]) -> Session {
        let game = Game::new(Rc::new(Appearances::read(&[]).unwrap()));
        let packages = packages.iter().map(|&(at, package)| (at, package.to_vec())).collect();
        Session::new(game, Source::Recording(packages))
    }

    /// The light of the world, which is a whole message.
    const LIGHT: &[u8] = &[0x82, 200, 215];

    #[test]
    fn a_recording_goes_at_the_pace_it_happened() {
        let mut session = session(&[(0, LIGHT), (3_600_000, LIGHT)]);
        let progress = session.update(|_| {});
        assert!(progress.changed && progress.ended.is_none());
        assert!(progress.next.is_some_and(|at| at > Instant::now()));
        assert_eq!(session.packages, 1);
        assert!(!session.update(|_| {}).changed);
        session.finish(|_, _| {});
        assert_eq!(session.packages, 2);
    }

    #[test]
    fn a_bad_package_ends_the_session_once() {
        let mut session = session(&[(0, LIGHT), (0, &[0x82, 200]), (0, LIGHT)]);
        assert!(session.update(|_| {}).ended.is_some());
        let after = session.update(|_| {});
        assert!(after.ended.is_none() && after.next.is_none() && !after.changed);
        assert_eq!(session.packages, 2);
        assert!(!session.leave());
    }
}
