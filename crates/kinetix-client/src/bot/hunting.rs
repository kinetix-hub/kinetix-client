// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The hunt in the game: the route that is walked, written or changed in the window, and what is said of it.

use kinetix_assets::Spells;
use kinetix_bot::{Act, Deal, Ended, Field, Hunt, Hunter, Land, MOST_STEPS, Phase, Recorder, Step, potion};
use kinetix_core::Position;
use kinetix_protocol::{Order, Spot, Target};
use kinetix_ui::Value;

use super::business::{Business, nearest_npc};
use super::ground::{Cost, Ground};
use super::importing::{Brought, Source};
use super::{PLACES, importing, routes, shown};
use crate::layouts::Layouts;
use crate::minimap::Journey;
use crate::stage::Stage;

const DATA: &str = "bot.hunt";
/// What the window asks for and writes.
const ASKED: &str = "bot-route";
/// Before a route is taken away.
pub const QUESTION: &str = "bot-forget-route";
/// The routes of other clients.
const IMPORT: &str = "bot-import";
const IMPORTED: &str = "bot.import";
/// What can be written in a route by hand.
const KINDS: [&str; 13] =
    ["walk", "label", "jump", "wait", "check", "keep", "sell", "bank", "withdraw", "buy", "travel", "talk", "say"];
/// The ones that say where to, or how long.
const WRITTEN: [&str; 8] = ["label", "jump", "wait", "check", "withdraw", "travel", "talk", "say"];

#[derive(Default)]
pub struct Hunting {
    pub business: Business,
    hunter: Option<Hunter>,
    journey: Journey,
    crosses: bool,
    recorder: Option<Recorder>,
    names: Vec<String>,
    sources: Vec<Source>,
    /// The route in use, and whether its file could not be read.
    name: String,
    is_refused: bool,
    steps: Vec<Step>,
    own: Position,
    /// Where the player wants it to begin.
    first: Option<usize>,
    ended: Option<Ended>,
    /// It stopped by itself, which the choices do not know yet, and neither does the player.
    is_over: bool,
    warns: bool,
    has_new_steps: bool,
    shown: Value,
}

/// What the hunt needs to know of the rest of the bot.
pub struct Around<'a> {
    pub ground: Ground<'a>,
    pub field: &'a Field<'a>,
    pub is_by_hand: bool,
    pub is_safe: bool,
    pub has_targets: bool,
    /// The routine is not done with what is beside the character.
    pub holds: bool,
    pub is_spared: &'a dyn Fn(u32) -> bool,
    pub amount: &'a dyn Fn(u16) -> u32,
    pub cost: Cost<'a>,
}

fn change(stage: &mut Stage, name: &str, value: Value) {
    let path = format!("{ASKED}.{name}");
    if stage.value(&path) != value {
        stage.change(&path, value);
    }
}

impl Hunting {
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        *self = Self { names: routes::names(layouts.shared()), has_new_steps: true, ..Self::default() };
        stage.change(ASKED, Value::map([("kind", "walk".into())]));
    }

    pub fn close(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.stop_recording(layouts);
        [QUESTION, IMPORT].iter().for_each(|window| stage.close(window));
        stage.change(ASKED, Value::Nil);
        *self = Self::default();
    }

    pub fn has_route(&self) -> bool {
        !self.steps.is_empty()
    }

    pub fn is_recording(&self) -> bool {
        self.recorder.is_some()
    }

    /// Someone may be chosen to be attacked.
    pub fn fights(&self) -> bool {
        self.hunter.as_ref().is_some_and(Hunter::fights)
    }

    /// It stopped by itself and the player was not told yet.
    pub fn take_warning(&mut self) -> bool {
        std::mem::take(&mut self.warns)
    }

    /// Someone or something is on the way that was asked for.
    pub fn refused(&mut self) {
        self.journey.give_up();
    }

    /// Reads another route when the player chooses it, and does what was pressed in the window.
    pub fn follow(&mut self, wanted: &str, ground: Ground<'_>, stage: &mut Stage, layouts: &Layouts) {
        self.own = ground.state.map().center().unwrap_or(self.own);
        if wanted != self.name {
            self.stop_recording(layouts);
            self.name = wanted.to_owned();
            let steps = routes::read(wanted, layouts.shared());
            self.is_refused = steps.is_none() && !wanted.is_empty();
            self.steps = steps.unwrap_or_default();
            self.has_changed();
            change(stage, "chosen", Value::Nil);
        }
        let path = format!("{ASKED}.asked");
        let asked = stage.text(&path);
        if asked.is_empty() {
            return;
        }
        stage.change(&path, Value::Nil);
        change(stage, "problem", Value::Nil);
        if let Some(problem) = self.obey(&asked, ground, stage, layouts) {
            change(stage, "problem", problem.into());
        }
    }

    /// Why it was not done, as the name of its text.
    fn obey(&mut self, asked: &str, ground: Ground<'_>, stage: &mut Stage, layouts: &Layouts) -> Option<&'static str> {
        let shared = layouts.shared();
        let route = format!("{PLACES}.hunt.route");
        if asked == "new" {
            let name = stage.text(&format!("{ASKED}.name")).trim().to_owned();
            if let Some(problem) = routes::name_problem(&name, &self.names) {
                return Some(problem);
            }
            self.create(name, Vec::new(), stage, layouts);
            change(stage, "name", Value::Nil);
            return None;
        }
        match asked {
            "import" => {
                self.list_sources(stage, layouts);
                stage.open_window(IMPORT);
                return None;
            }
            "bring" => {
                let problem = self.bring(stage, layouts).err();
                stage.change(&format!("{IMPORTED}.problem"), problem.map_or(Value::Nil, Value::from));
                return None;
            }
            "folder" => {
                if let Some(folder) = importing::folder(shared)
                    && let Err(error) = std::fs::create_dir_all(&folder).and_then(|()| open::that_detached(&folder))
                {
                    eprintln!("the folder of the routes did not open: {error}");
                }
                return None;
            }
            _ => {}
        }
        if self.name.is_empty() {
            return Some("no-route");
        }
        match asked {
            "ask" => stage.open_window(QUESTION),
            "forget" => {
                self.recorder = None;
                routes::forget(&self.name, shared);
                self.names.retain(|name| *name != self.name);
                stage.close(QUESTION);
                stage.change(&route, "".into());
            }
            // What is in its file would be lost.
            _ if self.is_refused => return Some("refused"),
            "record" if self.is_recording() => self.stop_recording(layouts),
            "record" => self.recorder = Some(Recorder::default()),
            // The recorder writes after the last one.
            _ if self.is_recording() => return Some("recording"),
            _ => return self.change_steps(asked, ground, stage, layouts),
        }
        None
    }

    fn create(&mut self, name: String, steps: Vec<Step>, stage: &mut Stage, layouts: &Layouts) {
        routes::write(&name, &steps, layouts.shared());
        self.names.push(name.clone());
        self.names.sort_by_key(|name| name.to_lowercase());
        self.stop_recording(layouts);
        (self.name, self.steps, self.is_refused) = (name.clone(), steps, false);
        self.has_changed();
        change(stage, "chosen", Value::Nil);
        stage.change(&format!("{PLACES}.hunt.route"), name.into());
    }

    fn list_sources(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.sources = importing::sources(layouts.shared());
        let source = |(place, source): (usize, &Source)| {
            Value::map([
                ("number", (place as u32 + 1).into()),
                ("name", source.name.as_str().into()),
                ("group", source.group.as_str().into()),
            ])
        };
        let list: Vec<_> = self.sources.iter().enumerate().map(source).collect();
        let files = if list.is_empty() { Value::Nil } else { Value::List(list) };
        stage.change(IMPORTED, Value::map([("files", files)]));
        change(stage, "source", Value::Nil);
    }

    /// Makes a route of the chosen file, or says why it cannot.
    fn bring(&mut self, stage: &mut Stage, layouts: &Layouts) -> Result<(), &'static str> {
        let chosen = stage.number(&format!("{ASKED}.source")).and_then(|number| (number as usize).checked_sub(1));
        let source = chosen.and_then(|place| self.sources.get(place)).ok_or("no-file")?;
        let Brought { steps, left, guessed } = importing::read(source).ok_or("not-a-route")?;
        let name = importing::free_name(&source.name, |name| routes::name_problem(name, &self.names));
        let name = name.ok_or("many-routes")?;
        let left: Vec<_> = left.iter().map(|(kind, count)| format!("{kind} ({count})")).collect();
        let result = Value::map([
            ("name", name.as_str().into()),
            ("count", (steps.len() as u32).into()),
            ("left", left.join(", ").into()),
            ("guessed", guessed.into()),
        ]);
        stage.change(&format!("{IMPORTED}.result"), result);
        self.create(name, steps, stage, layouts);
        Ok(())
    }

    /// What is written by hand, or why it cannot be.
    fn written(&self, kind: &str, text: &str, ground: Ground<'_>) -> Result<Step, &'static str> {
        let label = || routes::label_of(text).ok_or("bad-label");
        let talk = |deal: Deal| {
            let npc = nearest_npc(ground.state).ok_or("no-npc")?;
            Ok(Step::Talk { at: self.own, npc, deal })
        };
        match kind {
            "label" => label().map(Step::Label),
            "jump" => label().map(Step::Jump),
            "check" => label().map(Step::Check),
            "wait" => text.trim().parse().ok().and_then(routes::wait_of).map(Step::Wait).ok_or("bad-wait"),
            "keep" if !ground.state.has_stash_at_hand() => Err("no-depot"),
            "keep" => Ok(Step::Keep(self.own)),
            "sell" => talk(Deal::Sell),
            "bank" => talk(Deal::Bank),
            "buy" => talk(Deal::Buy),
            "say" => routes::text_of(text).map(Step::Say).ok_or("bad-text"),
            "talk" => talk(Deal::Say(routes::text_of(text).ok_or("bad-text")?)),
            "withdraw" => {
                let amount = text.trim().parse().ok().and_then(routes::amount_of);
                talk(Deal::Withdraw(amount.ok_or("bad-amount")?))
            }
            "travel" => talk(Deal::Travel(routes::label_of(text).ok_or("bad-place")?)),
            _ => Ok(Step::Walk(self.own)),
        }
    }

    fn change_steps(
        &mut self,
        asked: &str,
        ground: Ground<'_>,
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> Option<&'static str> {
        let chosen = stage.number(&format!("{ASKED}.chosen")).map(|number| number as usize);
        let chosen = chosen.and_then(|number| number.checked_sub(1)).filter(|place| *place < self.steps.len());
        if asked == "add" {
            if self.steps.len() >= MOST_STEPS {
                return Some("full");
            }
            let text = stage.text(&format!("{ASKED}.text"));
            let step = match self.written(&stage.text(&format!("{ASKED}.kind")), &text, ground) {
                Ok(step) => step,
                Err(problem) => return Some(problem),
            };
            // After the chosen one, or in the end.
            let place = chosen.map_or(self.steps.len(), |chosen| chosen + 1);
            self.steps.insert(place, step);
            change(stage, "text", Value::Nil);
            change(stage, "chosen", (place as u32 + 1).into());
        } else {
            let Some(chosen) = chosen else { return Some("no-step") };
            let other = match asked {
                "up" => chosen.checked_sub(1),
                "down" => Some(chosen + 1).filter(|other| *other < self.steps.len()),
                "erase" => {
                    self.steps.remove(chosen);
                    Some(chosen.min(self.steps.len().saturating_sub(1)))
                }
                "begin" => {
                    self.first = Some(chosen);
                    self.hunter = None;
                    return None;
                }
                _ => None,
            }?;
            if asked != "erase" {
                self.steps.swap(chosen, other);
            }
            change(stage, "chosen", (other as u32 + 1).into());
        }
        self.has_changed();
        routes::write(&self.name, &self.steps, layouts.shared());
        None
    }

    /// The points are other ones, so where it was no longer counts.
    fn has_changed(&mut self) {
        (self.hunter, self.first, self.has_new_steps) = (None, None, true);
    }

    /// Writes what the player does into the route.
    pub fn record(&mut self, orders: &[Order], ground: Ground<'_>, spells: &Spells, now: u64, layouts: &Layouts) {
        let (Some(recorder), Some(own)) = (&mut self.recorder, ground.state.map().center()) else { return };
        let before = self.steps.len();
        for order in orders {
            match order {
                Order::Step(way) => recorder.stepped(*way, now),
                Order::Path(ways) => recorder.sent(ways, now),
                Order::Use { what: Target { spot: Spot::Tile { at, .. }, id }, .. } if !ground.is_box(*id) => {
                    recorder.used(Step::Use { at: *at, item: *id }, now, &mut self.steps);
                }
                Order::UseWith(what, Target { spot: Spot::Tile { at, .. }, .. })
                    if spells.of_rune(what.id).is_none() && potion(what.id).is_none() =>
                {
                    recorder.used(Step::UseWith { at: *at, item: what.id }, now, &mut self.steps);
                }
                _ => {}
            }
        }
        recorder.follow(own, ground.looks(), now, &mut self.steps);
        self.steps.truncate(MOST_STEPS);
        if self.steps.len() != before {
            (self.has_new_steps, self.hunter) = (true, None);
            // The program may be closed at any time.
            routes::write(&self.name, &self.steps, layouts.shared());
        }
        if self.steps.len() >= MOST_STEPS {
            self.stop_recording(layouts);
        }
    }

    fn stop_recording(&mut self, layouts: &Layouts) {
        let Some(recorder) = self.recorder.take() else { return };
        recorder.end(&mut self.steps);
        self.steps.truncate(MOST_STEPS);
        (self.has_new_steps, self.first) = (true, None);
        routes::write(&self.name, &self.steps, layouts.shared());
    }

    #[cfg(test)]
    pub fn write_for_test(&mut self, steps: Vec<Step>) {
        self.steps = steps;
        self.has_changed();
    }

    #[cfg(test)]
    pub fn steps_for_test(&self) -> &[Step] {
        &self.steps
    }

    /// It is off. Says whether the character was on its way because of it.
    pub fn rest(&mut self) -> bool {
        self.journey.give_up();
        self.business.end();
        self.hunter.take().is_some_and(|hunter| hunter.phase() == Phase::Walking)
    }

    /// What to do now, with what to ask the server for.
    pub fn decide(&mut self, hunt: &Hunt, around: &Around<'_>, now: u64) -> Option<(Act, Order)> {
        if self.is_recording() || self.steps.is_empty() {
            return None;
        }
        let Around { ground, field, .. } = around;
        self.business.begin(ground.state);
        let mut hunter = match self.hunter.take() {
            Some(hunter) => hunter,
            None => match self
                .first
                .take()
                .map_or_else(|| Hunter::begin(&self.steps, field.own), |at| Ok(Hunter::begin_at(at)))
            {
                Ok(hunter) => {
                    self.ended = None;
                    hunter
                }
                Err(why) => {
                    self.end(why);
                    return None;
                }
            },
        };
        let monsters = field.monsters.iter().filter(|monster| monster.is_clear && monster.life > 0);
        let monsters: Vec<_> = monsters.filter(|monster| !(around.is_spared)(monster.id)).copied().collect();
        let corpses = if hunt.loots && ground.has_place() { ground.corpses() } else { Vec::new() };
        let target = field.target.filter(|target| target.is_monster && target.is_clear).map(|target| target.id);
        let act = self.business.look(*ground, |town| {
            let land = Land {
                own: field.own,
                is_by_hand: around.is_by_hand,
                is_safe: around.is_safe,
                has_targets: around.has_targets,
                target,
                monsters: &monsters,
                corpses: &corpses,
                holds: around.holds,
                ready: &|step| ground.ready(step),
                amount: around.amount,
                town,
            };
            hunter.decide(hunt, &self.steps, &land, now)
        });
        if let Some(why) = hunter.ended() {
            self.end(why);
            return None;
        }
        if hunter.phase() != Phase::Walking {
            self.journey.give_up();
        }
        if let Some(act @ &Act::Go { to, crosses }) = act.as_ref() {
            self.journey.go(to);
            self.crosses = crosses;
            hunter.did(act, field.own, now);
        }
        self.hunter = Some(hunter);
        if let Some(act) = act.filter(|act| !matches!(act, Act::Go { .. })) {
            self.journey.give_up();
            let order = ground.order(&act)?;
            return Some((act, order));
        }
        // Where there is no way it stays, and finds out that it does not move.
        let crosses = self.crosses;
        let (order, _) = self.journey.next(field.own, |at| (around.cost)(at, crosses));
        order.map(|order| (Act::Go { to: field.own, crosses }, order))
    }

    pub fn did(&mut self, act: &Act, now: u64) {
        if let Some(hunter) = &mut self.hunter {
            hunter.did(act, self.own, now);
        }
    }

    fn end(&mut self, why: Ended) {
        println!("the hunt stopped at step {}: {why:?}", self.hunter.as_ref().map_or(0, |hunter| hunter.point() + 1));
        self.journey.give_up();
        (self.hunter, self.ended, self.is_over, self.warns) = (None, Some(why), true, true);
    }

    pub fn take_end(&mut self) -> bool {
        std::mem::take(&mut self.is_over)
    }

    fn state(&self, is_on: bool) -> &'static str {
        if self.is_recording() {
            return "recording";
        }
        match (self.hunter.as_ref().filter(|_| is_on).map(Hunter::phase), self.ended) {
            (Some(Phase::Walking), _) => "walking",
            (Some(Phase::Fighting), _) => "fighting",
            (Some(Phase::Looting), _) => "looting",
            (Some(Phase::Waiting), _) => "waiting",
            (Some(Phase::Dealing), _) => "dealing",
            (Some(Phase::Paused), _) => "paused",
            (None, Some(Ended::Finished)) => "finished",
            (None, Some(Ended::Stuck)) => "stuck",
            (None, Some(Ended::Lost)) => "lost",
            (None, Some(Ended::NoLabel)) => "no-label",
            (None, Some(Ended::NoTool)) => "no-tool",
            (None, Some(Ended::Empty)) => "empty",
            (None, Some(Ended::NoAnswer)) => "no-answer",
            (None, Some(Ended::NoStash)) => "no-stash",
            (None, Some(Ended::Unsupplied)) => "unsupplied",
            (None, None) => "off",
        }
    }

    pub fn show(&mut self, is_on: bool, ground: Ground<'_>, stage: &mut Stage) {
        if std::mem::take(&mut self.has_new_steps) {
            let steps: Vec<_> = self.steps.iter().enumerate().map(|(place, step)| line(place, step, ground)).collect();
            stage.change(&format!("{DATA}.steps"), if steps.is_empty() { Value::Nil } else { Value::List(steps) });
        }
        let point = self.hunter.as_ref().map_or(Value::Nil, |hunter| (hunter.point() as u32 + 1).into());
        let list = |names: Vec<Value>| if names.is_empty() { Value::Nil } else { Value::List(names) };
        let shown = Value::map([
            ("state", self.state(is_on).into()),
            ("point", point),
            ("count", (self.steps.len() as u32).into()),
            ("recording", self.is_recording().into()),
            ("refused", self.is_refused.into()),
            ("names", list(self.names.iter().map(|name| name.as_str().into()).collect())),
            ("kinds", list(KINDS.map(Value::from).to_vec())),
            ("writes", WRITTEN.contains(&stage.text(&format!("{ASKED}.kind")).as_str()).into()),
        ]);
        if shown != self.shown
            && let Value::Map(all) = &shown
        {
            all.iter().for_each(|(name, value)| stage.change(&format!("{DATA}.{name}"), value.clone()));
            self.shown = shown;
        }
    }
}

/// A step as the window lists it.
fn line(place: usize, step: &Step, ground: Ground<'_>) -> Value {
    let kind = match step {
        Step::Stairs(_, way) => format!("stairs-{}", routes::name_of(*way)),
        Step::Use { item: 0, .. } => "use-any".to_owned(),
        Step::Talk { npc, deal: Deal::Say(_), .. } if npc.is_empty() => "talk-near".to_owned(),
        step => routes::kind_of(step).to_owned(),
    };
    let what = match step {
        Step::Use { item, .. } | Step::UseWith { item, .. } => shown::name_of(*item, ground.files),
        Step::Label(name) | Step::Jump(name) | Step::Check(name) => name.clone(),
        Step::Say(text) | Step::Talk { deal: Deal::Travel(text) | Deal::Say(text), .. } => text.clone(),
        Step::Talk { deal: Deal::Withdraw(amount), .. } => amount.to_string(),
        Step::Wait(seconds) => seconds.to_string(),
        Step::Walk(_) | Step::Stairs(..) | Step::Talk { .. } | Step::Keep(_) => String::new(),
    };
    let npc = if let Step::Talk { npc, .. } = step { npc.as_str() } else { "" };
    let at = step.place().map(|at| format!("{}, {}, {}", at.x, at.y, at.z)).unwrap_or_default();
    Value::map([
        ("number", (place as u32 + 1).into()),
        ("kind", kind.into()),
        ("what", what.into()),
        ("npc", npc.into()),
        ("at", at.into()),
    ])
}
