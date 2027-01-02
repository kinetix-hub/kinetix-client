// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bot in the game: what the player chose for it, what it sees, what it asks for and what the windows say of it.
//!
//! What it does is decided in `kinetix-bot`. It always begins off, and is of one character.

mod business;
mod choices;
mod chooser;
mod ground;
mod hands;
mod hunting;
mod importing;
mod routes;
mod shown;
mod sight;
mod stances;
mod surroundings;

use std::rc::Rc;
use std::time::{Duration, Instant};

use kinetix_assets::{Appearances, Spells};
use kinetix_bot::{Act, Bot, Chore, Doing, Pile, Reach};
use kinetix_protocol::{Aim, Message, Order, Spot, Target};
use kinetix_state::State;
use kinetix_ui::Value;

use self::choices::Choices;
use self::chooser::Chooser;
use self::ground::{Cost, Ground};
use self::hands::ByHand;
use self::hunting::{Around, Hunting};
use self::sight::Sight;
use self::stances::Stances;
use self::surroundings::{Surroundings, corpses, dummy};
use crate::action_bars::Waits;
use crate::fight::Fight;
use crate::layouts::Layouts;
use crate::stage::Stage;

const DATA: &str = "bot";
/// What the player turns and writes in the windows.
const PLACES: &str = "layout.bot";
/// Which part of it is seen.
const PAGE: &str = "layout.bot.page";
const ON: &str = "layout.bot.on";
/// The hunt turns itself off when it cannot go on.
const HUNTS: &str = "layout.bot.hunt.on";
/// How often the hunt looks around even if nothing happens.
const LOOK: Duration = Duration::from_millis(250);
/// With this much food left, in seconds, the routine looks for more.
const HUNGER: u32 = 59;
/// Where it is kept. Only of this character: another one has other spells.
const PART: &str = "bot";
pub const WINDOW: &str = "bot";
/// Always seen while the bot is on.
const STATUS: &str = "bot-status";
const TERMS: &str = "bot-terms";
const ANSWER: &str = "bot-terms.answer";
/// Wherever the character has it.
const ANYWHERE: Spot = Spot::Worn(0);

/// What it looks at. `by_hand` is what the player asked for since the last time.
pub struct Seen<'a> {
    pub state: &'a State,
    pub files: &'a Appearances,
    pub fight: &'a Fight,
    pub waits: &'a Waits,
    pub by_hand: &'a [Order],
    pub cost: Cost<'a>,
}

pub struct Runner {
    spells: Rc<Spells>,
    bot: Bot,
    start: Instant,
    is_on: bool,
    /// The player read what it is to play with a bot.
    has_agreed: bool,
    choices: Choices,
    chooser: Chooser,
    hands: ByHand,
    stances: Stances,
    hunting: Hunting,
    surroundings: Surroundings,
    /// The choices as they were last read.
    read: Value,
    shown: Value,
    /// What it did last, as the player reads it.
    last: Option<String>,
    /// Why it turned itself off.
    stopped: Option<&'static str>,
    next: Option<Instant>,
}

impl Runner {
    pub fn new(spells: Rc<Spells>) -> Self {
        Self {
            spells,
            bot: Bot::default(),
            start: Instant::now(),
            is_on: false,
            has_agreed: false,
            choices: Choices::first(),
            chooser: Chooser::default(),
            hands: ByHand::default(),
            stances: Stances::default(),
            hunting: Hunting::default(),
            surroundings: Surroundings::default(),
            read: Value::Nil,
            shown: Value::Nil,
            last: None,
            stopped: None,
            next: None,
        }
    }

    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let kept = layouts.read_own(PART);
        self.has_agreed = choices::has_agreed(kept.as_ref());
        self.choices = Choices::open(kept);
        self.is_on = false;
        self.chooser = Chooser::default();
        self.hunting.open(stage, layouts);
        [DATA, TERMS, chooser::WINDOW].iter().for_each(|data| stage.change(data, Value::Nil));
        stage.change(PLACES, self.choices.value());
        stage.change(PAGE, "healing".into());
        self.read = stage.value(PLACES);
        self.shown = Value::Nil;
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.hunting.close(stage, layouts);
        [WINDOW, STATUS, TERMS, chooser::WINDOW].iter().for_each(|window| stage.close(window));
        stage.change(DATA, Value::Nil);
        stage.change(PLACES, Value::Nil);
        *self = Self::new(std::mem::take(&mut self.spells));
    }

    pub fn toggle(stage: &mut Stage) {
        let is_on = stage.is_true(ON);
        stage.change(ON, (!is_on).into());
    }

    /// Turns it off because of something that happened. True when it was on.
    pub fn stop(&mut self, reason: &'static str, stage: &mut Stage) -> bool {
        let was_on = std::mem::take(&mut self.is_on);
        if was_on {
            println!("the bot stopped: {reason}");
            self.stopped = Some(reason);
            stage.change(ON, false.into());
            self.tell_state(stage);
        }
        was_on
    }

    pub fn hear(&mut self, message: &Message) {
        self.stances.hear(message, &self.spells);
        if let Message::StepRefused(_) = message {
            self.hunting.refused();
        }
        self.hunting.business.hear(message);
        self.surroundings.hear(message);
    }

    /// Something stopped by itself, and the player may be looking at something else.
    pub fn take_warning(&mut self) -> bool {
        self.hunting.take_warning()
    }

    /// The player wants the character back when the connection is lost while it plays.
    pub fn returns(&self) -> bool {
        self.choices.routine.returns
    }

    /// The character is back after the connection fell.
    pub fn go_on(&self, stage: &mut Stage) {
        if self.has_agreed && self.returns() {
            stage.change(ON, true.into());
        }
    }

    fn milliseconds(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.start).as_millis() as u64
    }

    /// Follows the windows and says what it would do now. Who asks for it tells with `did` what was accepted.
    pub fn update(
        &mut self,
        now: Instant,
        seen: Seen<'_>,
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> Vec<(Doing, Order)> {
        if self.read == Value::Nil {
            return Vec::new();
        }
        let (spells, stances, milliseconds) = (self.spells.clone(), self.stances.clone(), self.milliseconds(now));
        let (food, is_training) = (self.surroundings.food(now), self.surroundings.is_training);
        let Seen { state, files, fight, waits, by_hand, cost } = seen;
        let ground = Ground { state, files };
        self.hands.follow(by_hand, state.map().center(), &spells, now);
        let sight = Sight { state, files, spells: &spells, waits, fight, stances: &stances, now, is_training };
        self.chooser.update(&sight, stage);
        self.follow(stage, layouts);
        self.hunting.follow(&self.choices.route, ground, stage, layouts);
        self.hunting.record(by_hand, ground, &spells, milliseconds, layouts);
        let hunts = self.is_on && self.choices.hunt.is_on;
        let mut orders = Vec::new();
        if !hunts && self.hunting.rest() {
            orders.push((Doing::Act(Act::Halt), Order::StopWalking));
        }
        if self.is_on && !stage.interface.is_open(STATUS) {
            stage.open_window(STATUS);
        }
        let is_seen = [WINDOW, STATUS].iter().any(|window| stage.interface.is_open(window));
        self.next = None;
        if !self.is_on && !is_seen {
            return orders;
        }
        let Choices { healing, combat, hunt, routine, .. } = &self.choices;
        let crowd = sight.crowd(healing, combat, hunts);
        let mut view = sight.view(&crowd, &self.hands);
        let reach = Reach {
            food,
            is_by_hand: self.hands.moves() || fight.followed().is_some(),
            hunts,
            loots: hunt.loots,
            dummy: &|is_far| dummy(ground, is_far),
            coins: &|| self.surroundings.coins(ground),
            corpses: &|| corpses(ground),
        };
        let holds = self.is_on && self.bot.stays(routine, &view, &reach, milliseconds);
        if hunts && let Some(field) = &mut view.field {
            let around = Around {
                ground,
                field,
                is_by_hand: reach.is_by_hand,
                is_safe: view.is_safe,
                has_targets: combat.targets,
                holds,
                is_spared: &|creature| self.bot.is_spared(creature),
                amount: &|thing| view.game.amount(thing),
                cost,
            };
            let wanted = self.hunting.decide(hunt, &around, milliseconds);
            orders.extend(wanted.map(|(act, order)| (Doing::Act(act), order)));
            field.can_choose &= self.hunting.fights();
            if self.hunting.take_end() {
                stage.change(HUNTS, false.into());
            }
        }
        if is_seen {
            let shown = shown::data(
                &self.choices,
                (self.hunting.has_route(), ground.has_place()),
                (&view, &reach),
                files,
                &stage.interface,
            );
            if shown != self.shown {
                stage.change(&format!("{DATA}.details"), shown.clone());
                self.shown = shown;
            }
            self.hunting.show(hunts, ground, stage);
            self.tell_state(stage);
            let target = fight.attacked().and_then(|id| state.creatures().get(id)).map(|target| target.name.clone());
            let (path, target) = (format!("{DATA}.target"), target.map_or(Value::Nil, Value::from));
            if stage.value(&path) != target {
                stage.change(&path, target);
            }
        }
        if !self.is_on {
            return orders;
        }
        let mut wanted = self.bot.decide(healing, combat, &view, milliseconds);
        // The server does one thing with the hands at a time.
        if wanted.is_empty() && orders.is_empty() {
            wanted.extend(self.bot.idle(routine, &view, &reach, milliseconds));
        }
        let hunger = Duration::from_secs(food.saturating_sub(HUNGER).into());
        let hunger = (routine.eats && !hunger.is_zero()).then(|| now + hunger);
        let look = hunts.then(|| now + LOOK);
        self.next = sight.next().into_iter().chain(self.hands.next()).chain(look).chain(hunger).min();
        let own = state.greeting().map(|greeting| greeting.player);
        let order = |doing: Doing| {
            let order = match &doing {
                Doing::Cast { words, at_target, .. } => {
                    Order::Cast { words: words.clone(), aim: if *at_target { Aim::Target } else { Aim::Ahead } }
                }
                Doing::Throw { rune, creature, .. } => {
                    Order::UseOn { what: Target { spot: ANYWHERE, id: *rune }, creature: *creature }
                }
                // The hunt says by itself what to ask for.
                Doing::Act(_) => return None,
                Doing::Chore(chore) => surroundings::order(ground, chore)?,
                Doing::Attack { creature } => Order::Attack { creature: *creature, count: 0 },
                Doing::Drink { potion } => {
                    Order::UseOn { what: Target { spot: ANYWHERE, id: *potion }, creature: own? }
                }
            };
            Some((doing, order))
        };
        orders.extend(wanted.into_iter().filter_map(order));
        orders
    }

    /// What was asked for will leave.
    pub fn did(&mut self, doing: &Doing, now: Instant, files: &Appearances) {
        let milliseconds = self.milliseconds(now);
        if let Doing::Act(act) = doing {
            if let Act::LetGo { creature } = act {
                self.bot.spare(*creature, milliseconds);
            }
            return self.hunting.did(act, milliseconds);
        }
        self.bot.did(doing, milliseconds);
        self.last = match doing {
            Doing::Cast { words, .. } => Some(words.clone()),
            Doing::Drink { potion: thing } | Doing::Throw { rune: thing, .. } => Some(shown::name_of(*thing, files)),
            Doing::Chore(
                Chore::Eat(thing)
                | Chore::Change(Pile { coin: thing, .. })
                | Chore::Exercise { weapon: thing, .. }
                | Chore::Open { tool: thing, .. },
            ) => Some(shown::name_of(*thing, files)),
            // It is said as who is attacked.
            Doing::Attack { .. } | Doing::Act(_) => return,
        };
    }

    /// When something can be done again, or the server is late.
    pub fn wake_at(&self) -> Option<Instant> {
        let answer = self
            .bot
            .wake_at(self.milliseconds(Instant::now()))
            .filter(|_| self.is_on)
            .map(|at| self.start + Duration::from_millis(at));
        self.next.into_iter().chain(answer).min()
    }

    /// What was turned or written in the windows.
    fn follow(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let mut has_changed = false;
        if stage.interface.is_open(TERMS) && stage.is_true(ANSWER) {
            stage.close(TERMS);
            (self.has_agreed, has_changed) = (true, true);
            stage.change(ON, true.into());
        }
        let wants = stage.is_true(ON);
        if wants && !self.has_agreed {
            stage.change(ON, false.into());
            stage.change(TERMS, Value::Nil);
            stage.open_window(TERMS);
        } else if wants != self.is_on {
            println!("the bot is {}", if wants { "on" } else { "off" });
            (self.is_on, self.stopped) = (wants, None);
        }
        let read = stage.value(PLACES);
        if read != self.read {
            let choices = Choices::read(&read);
            has_changed |= choices != self.choices;
            self.choices = choices;
            self.read = read;
        }
        if has_changed {
            layouts.keep_own(PART, Some(self.choices.kept(self.has_agreed)));
        }
    }

    fn tell_state(&self, stage: &mut Stage) {
        let state = match (self.is_on, self.stopped) {
            (true, _) if !self.choices.is_on() => "idle",
            (true, _) => "on",
            (false, Some(reason)) => reason,
            (false, None) => "off",
        };
        let path = format!("{DATA}.state");
        if stage.text(&path) != state {
            stage.change(&path, state.into());
        }
        let (path, last) = (format!("{DATA}.last"), self.last.clone().map_or(Value::Nil, Value::from));
        if stage.value(&path) != last {
            stage.change(&path, last);
        }
    }
}

#[cfg(test)]
mod tests;
