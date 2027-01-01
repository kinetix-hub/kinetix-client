// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Wheel of Destiny: the points of each slice, what they give, and the presets of the player.

mod atelier;
mod bench;
mod board;
mod code;
mod dialogs;
mod frame;
mod mods;
mod perks;
mod presets;
mod prices;
mod reshape;
mod shown;
mod summary;
#[cfg(test)]
mod tests;
mod told;
mod view;
mod words;
mod workshop;

use std::rc::Rc;
use std::time::Instant;

use arboard::Clipboard;
use kinetix_assets::{Appearances, Spells};
use kinetix_protocol::{GemRequest, Message, Order, Wheel, WheelNews, WheelRequest};
use kinetix_ui::Value;

use crate::game::Game;
use crate::layouts::Layouts;
use crate::spell_list::open_spells;
use crate::stage::Stage;
use atelier::Atelier;
use board::{BOARD, DOMAINS};
use dialogs::{Naming, Origin, Question};
use presets::{Plan, Presets};
use prices::Means;
use reshape::Drawn;
use shown::Place;
use view::View;
use words::Words;
use workshop::Workshop;

pub const WINDOW: &str = "wheel";
const DATA: &str = "wheel";
/// What the player does in the window.
const CHOICE: &str = "wheel-choice";
/// Where the presets of a character are kept.
const KEPT: &str = "wheel-presets";
const PAGE: &str = "wheel";
/// How the server numbers the gold in the bank and with the character, and the fragments.
const GOLD: [u8; 2] = [0, 1];
const LESSER: u8 = 0x54;
const GREATER: u8 = 0x55;
/// And the gems that were not revealed, by their quality.
const UNREVEALED: [u8; 3] = [0x51, 0x52, 0x53];

#[derive(Default)]
pub struct Destiny {
    /// What the server told since the last frame.
    came: Option<(u32, Option<Wheel>)>,
    /// The player asked for a wheel, so it opens when it comes.
    waits: bool,
    view: Option<View>,
    presets: Presets,
    question: Option<Question>,
    naming: Option<Naming>,
    spells: Option<Rc<Spells>>,
    pointed: Option<Place>,
    is_open: bool,
    is_stale: bool,
    means: Means,
    language: String,
    atelier: Atelier,
    workshop: Workshop,
    /// The place of a gem that is being drawn again, and what came of it.
    drawn: Option<Drawn>,
    drew: Option<[u8; 3]>,
    /// The light in the workshop, and when it goes on.
    frame: u32,
    /// The page that was seen in the last frame.
    page: String,
    next_frame: Option<Instant>,
}

fn choice(name: &str) -> String {
    format!("{CHOICE}.{name}")
}

fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    let value = stage.value(&choice(name));
    if value == Value::Nil {
        return None;
    }
    stage.change(&choice(name), Value::Nil);
    Some(value)
}

/// What a list of choices is made of.
fn names(all: impl IntoIterator<Item = &'static str>) -> Value {
    Value::List(all.into_iter().map(Value::from).collect())
}

fn taken(stage: &mut Stage, name: &str) -> Option<usize> {
    take(stage, name)?.number().map(|number| number as usize)
}

fn taken_text(stage: &mut Stage, name: &str) -> Option<String> {
    match take(stage, name)? {
        Value::Text(text) => Some(text.to_string()),
        _ => None,
    }
}

fn put(stage: &mut Stage, name: &str, value: Value) {
    let path = format!("{DATA}.{name}");
    if stage.value(&path) != value {
        stage.change(&path, value);
    }
}

/// From 1 to 5, as in the messages of the wheel.
fn vocation_of(game: &Game) -> Option<u8> {
    Some(game.state.standing().vocation % 10).filter(|vocation| (1..=5).contains(vocation))
}

impl Destiny {
    pub fn hear(&mut self, message: &Message) {
        let Message::Wheel(news) = message else { return };
        match &**news {
            WheelNews::Told { player, wheel } => self.came = Some((*player, wheel.clone())),
            WheelNews::Revealed(gem) => {
                self.atelier.reveal(*gem);
                self.is_stale = true;
            }
            WheelNews::Reshaped { mods, .. } => self.drew = Some(*mods),
        }
    }

    /// Reads the presets of this character.
    pub fn open(&mut self, layouts: &Layouts) {
        self.presets = Presets::read(layouts.read_own(KEPT).as_ref());
    }

    pub fn close(&mut self, stage: &mut Stage) {
        *self = Self::default();
        for window in [WINDOW, dialogs::QUESTION, dialogs::NAMING, reshape::WINDOW] {
            stage.change(window, Value::Nil);
            stage.close(window);
        }
        stage.change(CHOICE, Value::Nil);
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: Instant, game: &Game, stage: &mut Stage, layouts: &Layouts) -> Vec<Order> {
        let means = self.means_of(game);
        if self.means != means || self.language != stage.interface.language() {
            (self.means, self.is_stale) = (means, true);
            stage.interface.language().clone_into(&mut self.language);
        }
        let mut orders = Vec::new();
        if let Some(other) = taken(stage, "of") {
            // Without a number it is the own one.
            let player = Some(other as u32).filter(|player| *player != 0).or(game.own());
            self.waits = true;
            orders.extend(player.map(WheelRequest::Ask));
        }
        self.receive(game, stage, layouts);
        orders.extend(self.follow_window(game, stage));
        orders.extend(self.answer(game, stage, layouts));
        if self.is_open {
            orders.extend(self.obey(stage, layouts));
            orders.extend(self.follow_pages(stage));
            orders.extend(self.choose_mod(stage));
            self.show(&game.appearances, stage);
            self.light(now, stage);
        }
        orders.into_iter().map(|request| Order::Wheel(Box::new(request))).collect()
    }

    /// When the light in the workshop goes on.
    pub fn wake_at(&self) -> Option<Instant> {
        self.next_frame
    }

    fn means_of(&self, game: &Game) -> Means {
        let owned = |kind| game.state.resource(kind);
        Means {
            has_premium: game.state.standing().has_premium,
            can_change: self.view.as_ref().is_some_and(|view| view.rights(true).can_take),
            gold: GOLD.into_iter().map(owned).fold(0, u64::saturating_add),
            fragments: [LESSER, GREATER].map(owned),
            unrevealed: UNREVEALED.map(owned),
        }
    }

    /// Shows what the server told.
    fn receive(&mut self, game: &Game, stage: &mut Stage, layouts: &Layouts) {
        let Some((player, wheel)) = self.came.take() else { return };
        if !std::mem::take(&mut self.waits) && !self.is_open {
            return;
        }
        let is_own = game.own() == Some(player);
        let Some(wheel) = wheel else {
            stage.close(WINDOW);
            (self.is_open, self.view) = (false, None);
            return self.ask(Question::None { has_preview: is_own && vocation_of(game).is_some() }, stage);
        };
        match &mut self.view {
            Some(view) if view.is_own && is_own => {
                view.tell(wheel);
                self.is_stale = true;
            }
            _ => {
                // Who was looked at closely may be far away by now.
                let is_inspected = stage.number("inspect.character.id") == Some(player.into());
                let inspected = || is_inspected.then(|| stage.text("inspect.character.player"));
                let name = game.state.creatures().get(player).map(|creature| creature.name.clone()).or_else(inspected);
                self.view = Some(View::new(is_own, name.unwrap_or_default(), wheel));
                self.start(stage);
            }
        }
        let Some(view) = self.view.as_ref().filter(|_| is_own) else { return };
        if view.is_preview() {
            return;
        }
        let was_adjusted = self.presets.follow(&view.wheel, view.total(), !view.is_dirty());
        self.keep(layouts);
        if was_adjusted {
            self.ask(Question::Adjusted, stage);
        }
    }

    fn start(&mut self, stage: &mut Stage) {
        (self.is_open, self.is_stale, self.pointed) = (true, true, None);
        let has_all = stage.value(&choice("adds-up"));
        stage.change(CHOICE, Value::map([("page", PAGE.into()), ("side", "information".into()), ("adds-up", has_all)]));
        Atelier::start(stage);
        Workshop::start(stage);
        (self.atelier, self.workshop) = Default::default();
        stage.open_window(WINDOW);
    }

    /// The player opens it by its button, and closes it.
    fn follow_window(&mut self, game: &Game, stage: &mut Stage) -> Option<WheelRequest> {
        match (stage.interface.is_open(WINDOW), self.is_open) {
            (true, false) => {
                (self.is_open, self.is_stale, self.waits) = (true, true, true);
                game.own().map(WheelRequest::Ask)
            }
            (false, true) => {
                if let Some(view) = self.view.take().filter(|view| view.is_own) {
                    self.presets.settle(&Plan::of(&view.wheel));
                }
                (self.is_open, self.naming, self.drawn, self.next_frame) = (false, None, None, None);
                stage.change(DATA, Value::Nil);
                stage.close(dialogs::NAMING);
                stage.close(reshape::WINDOW);
                if !matches!(self.question, Some(Question::None { .. })) {
                    self.question = None;
                    stage.close(dialogs::QUESTION);
                }
                None
            }
            _ => None,
        }
    }

    fn keep(&self, layouts: &Layouts) {
        if let Some(view) = self.view.as_ref().filter(|view| view.is_own && !view.is_preview()) {
            layouts.keep_own(KEPT, Some(self.presets.kept(&view.wheel)));
        }
    }

    fn ask(&mut self, question: Question, stage: &mut Stage) {
        let name = self.presets.current().map(|preset| preset.name.clone()).unwrap_or_default();
        question.open(&name, stage.is_true("links.wheel-planner"), stage);
        self.question = Some(question);
    }

    /// Keeps what was changed and tells the server.
    fn apply(&mut self, layouts: &Layouts) -> Option<WheelRequest> {
        let view = self.view.as_ref().filter(|view| view.is_own && !view.is_preview())?;
        let plan = view.plan;
        self.presets.keep(plan);
        self.keep(layouts);
        self.is_stale = true;
        Some(WheelRequest::Apply { slices: plan.points, vessels: plan.vessels })
    }

    /// Does what was answered to a question.
    fn answer(&mut self, game: &Game, stage: &mut Stage, layouts: &Layouts) -> Option<WheelRequest> {
        if self.question.is_some() && !stage.interface.is_open(dialogs::QUESTION) {
            self.question = None;
        }
        let answer = taken_text(stage, "answer")?;
        let question = self.question.take()?;
        stage.close(dialogs::QUESTION);
        self.is_stale = true;
        match (question, answer.as_str()) {
            (Question::Close, "yes") => {
                stage.close(WINDOW);
                return self.apply(layouts);
            }
            (Question::Close, _) => stage.close(WINDOW),
            (Question::Change(to), "yes") => {
                let request = self.apply(layouts);
                self.change_preset(to);
                return request;
            }
            (Question::Change(to), _) => self.change_preset(to),
            (Question::Copy(code), "code") => copy(&code),
            (Question::Copy(code), "url") => copy(&format!("{}{code}", stage.text("links.addresses.wheel-planner"))),
            (Question::Delete, "yes") => {
                self.presets.delete();
                self.keep(layouts);
                self.change_preset(self.presets.current);
            }
            (Question::Dismantle(gem), "yes") => {
                // It may have been put in a vessel or locked since it was asked.
                let view = self.view.as_ref()?;
                let gem = self.atelier.to_dismantle(view, &self.means).filter(|own| *own == gem);
                return gem.map(|gem| WheelRequest::Gem(GemRequest::Dismantle(gem)));
            }
            (Question::None { .. }, "preview") => {
                let wheel = vocation_of(game).map(view::empty);
                self.view = wheel.map(|wheel| View::new(true, String::new(), wheel));
                self.start(stage);
            }
            _ => {}
        }
        None
    }

    fn change_preset(&mut self, to: usize) {
        if let (Some(preset), Some(view)) = (self.presets.all.get(to), &mut self.view) {
            (self.presets.current, view.plan, self.is_stale) = (to, preset.plan, true);
        }
    }

    /// The current preset is not as it is kept.
    fn is_preset_changed(&self) -> bool {
        let plan = self.view.as_ref().map(|view| view.plan);
        self.presets.current().is_some_and(|preset| Some(preset.plan) != plan)
    }

    fn obey(&mut self, stage: &mut Stage, layouts: &Layouts) -> Option<WheelRequest> {
        let step = stage.interface.stride() as u32;
        let view = self.view.as_mut()?;
        let before = (view.plan, view.chosen);
        if let Some(slice) = taken(stage, "slice") {
            view.chosen = (slice < BOARD.len()).then_some(Place::Slice(slice));
        }
        if let Some(slice) = taken(stage, "turn") {
            view.chosen = (slice < BOARD.len()).then_some(Place::Slice(slice));
            view.turn(slice, step);
        }
        if let Some(domain) = taken(stage, "large") {
            view.chosen = DOMAINS.get(domain).copied().map(Place::Large);
        }
        let act = taken_text(stage, "act").unwrap_or_default();
        if let Some(Place::Slice(slice)) = view.chosen {
            match act.as_str() {
                "less-all" => view.take(slice, u32::MAX),
                "less" => view.take(slice, step),
                "more" => view.add(slice, step),
                "more-all" => view.add(slice, u32::MAX),
                _ => {}
            }
        }
        if act == "reset" {
            view.empty();
        }
        self.is_stale |= before != (view.plan, view.chosen);
        let is_dirty = view.is_dirty();
        let can_manage = view.rights(true).can_take;
        if let Some(to) = taken(stage, "preset").filter(|to| can_manage && *to != self.presets.current) {
            if self.is_preset_changed() { self.ask(Question::Change(to), stage) } else { self.change_preset(to) }
        }
        self.name_preset(stage, layouts);
        match act.as_str() {
            "ok" => {
                stage.close(WINDOW);
                return self.apply(layouts);
            }
            "apply" => return self.apply(layouts),
            "close" if is_dirty => self.ask(Question::Close, stage),
            "close" => stage.close(WINDOW),
            "copy" => copy(&self.code().unwrap_or_default()),
            "export" => {
                if let Some(code) = self.code() {
                    self.ask(Question::Copy(code), stage);
                }
            }
            "to-atelier" => stage.change(&choice("page"), "atelier".into()),
            "place" | "dismantle" | "improve" => return self.work(&act, stage),
            _ if act.starts_with("reshape-") || act.starts_with("reveal-") => return self.work(&act, stage),
            _ if can_manage => self.manage(&act, stage),
            _ => {}
        }
        None
    }

    fn manage(&mut self, act: &str, stage: &mut Stage) {
        let current = self.presets.current().map(|preset| preset.name.clone()).unwrap_or_default();
        let has_room = self.presets.all.len() < presets::MOST;
        match act {
            "new" if has_room => self.naming = Some(Naming::open("empty", &current, stage)),
            "import" if has_room => self.naming = Some(Naming::open("import", &current, stage)),
            "rename" if !self.is_preset_changed() => self.naming = Some(Naming::open("", &current, stage)),
            "delete" if self.presets.all.len() > 1 => self.ask(Question::Delete, stage),
            _ => {}
        }
    }

    /// Follows the window where a preset gets its name.
    fn name_preset(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let has_agreed = take(stage, "agreed").is_some();
        let (Some(naming), Some(view)) = (&mut self.naming, &mut self.view) else { return };
        if !stage.interface.is_open(dialogs::NAMING) {
            self.naming = None;
            return;
        }
        naming.look(&self.presets.all, view.wheel.vocation, stage);
        let Some((name, origin)) = naming.agreed(stage).filter(|_| has_agreed) else { return };
        let is_old = matches!(&origin, Origin::Code(code) if code.is_old);
        if naming.is_rename {
            self.presets.rename(&name);
        } else {
            let plan = match origin {
                Origin::Empty => Plan::default(),
                Origin::Copy => view.plan,
                Origin::Code(code) => {
                    let mut points = code.points;
                    board::fit(&mut points, view.total());
                    Plan::found(points, &code.gems, &view.wheel)
                }
            };
            self.presets.add(&name, plan);
            view.plan = plan;
        }
        (self.naming, self.is_stale) = (None, true);
        stage.close(dialogs::NAMING);
        self.keep(layouts);
        if is_old {
            self.ask(Question::Old, stage);
        }
    }

    /// The code of what is seen.
    fn code(&self) -> Option<String> {
        let view = self.view.as_ref()?;
        code::write(view.wheel.vocation, &view.plan.points, &view.plan.mods(&view.wheel))
    }

    fn pointed_at(stage: &Stage) -> Option<Place> {
        let is_over = |class: &str| stage.interface.is_pointed(&format!("#wheel .{class}"));
        if is_over("wheel-slice") {
            return (0..BOARD.len()).find(|at| is_over(&format!("slice-{at}"))).map(Place::Slice);
        }
        let domain =
            is_over("wheel-large").then(|| (0..DOMAINS.len()).find(|at| is_over(&format!("large-{at}"))))??;
        DOMAINS.get(domain).copied().map(Place::Large)
    }

    fn show(&mut self, files: &Appearances, stage: &mut Stage) {
        let pointed = Self::pointed_at(stage);
        let is_stale = std::mem::take(&mut self.is_stale);
        let has_moved = std::mem::replace(&mut self.pointed, pointed) != pointed;
        if !is_stale && !has_moved {
            return;
        }
        let Some(view) = &self.view else { return };
        let spells = self.spells.get_or_insert_with(|| open_spells(stage.root())).clone();
        let effects = view.effects();
        let words = Words {
            vocation: view.wheel.vocation,
            points: &view.plan.points,
            effects: &effects,
            interface: &stage.interface,
            spells: &spells,
        };
        let rights = view.rights(self.means.has_premium);
        let told = |place: Option<Place>| place.map_or(Value::Nil, |place| words.told(place, rights));
        let pointed = told(pointed);
        if !is_stale {
            return put(stage, "pointed", pointed);
        }
        let Means { gold, fragments: [lesser, greater], .. } = self.means;
        let purse = [gold, lesser, greater];
        let is_seen = |page: &str| view.is_own && self.page == page;
        let atelier = is_seen("atelier").then(|| self.atelier.told(&words, view, &self.means, files));
        let workshop = is_seen("workshop").then(|| self.workshop.told(&words, view, &self.means));
        let parts = [
            ("atelier", atelier.unwrap_or_default()),
            ("workshop", workshop.unwrap_or_default()),
            ("pointed", pointed),
            ("chosen", told(view.chosen)),
            ("drawing", words.drawing(view.chosen)),
            ("summary", words.summary()),
            ("points", words.points(view, files)),
            ("head", words.head(view, self.means.has_premium)),
            ("foot", words.foot(view, &self.presets, purse, self.is_preset_changed())),
        ];
        for (name, value) in parts {
            put(stage, name, value);
        }
        self.atelier.write_back(stage);
        self.workshop.write_back(stage);
    }
}

fn copy(text: &str) {
    if let Err(error) = Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text)) {
        eprintln!("the code of the wheel was not copied: {error}");
    }
}
