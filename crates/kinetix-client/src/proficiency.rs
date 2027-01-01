// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character learns about its weapons: how far it is with each one, the perks it picks and how it shapes them.

mod list;
mod perks;
mod question;
mod shaping;
mod shown;
#[cfg(test)]
mod tests;
mod tree;
mod words;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use kinetix_assets::{Perk, Spells};
use kinetix_protocol::{
    CloserWindow, Message, Order, PerkWork, ProficiencyNews, ProficiencyRequest, ShapedPerk, WeaponSkill,
};
use kinetix_ui::Value;

use crate::character::is_under;
use crate::game::Game;
use crate::spell_list::open_spells;
use crate::stage::Stage;
use list::List;
use question::{QUESTION, Question};
use shaping::{Means, OPTIONS, RESHAPE, SHAPE};
use tree::Learned;
use words::Words;

pub const WINDOW: &str = "proficiency";
const DATA: &str = "proficiency";
/// What the player does in the window.
const CHOICE: &str = "proficiency-choice";
/// How the server numbers the dust of the forge.
const DUST: u8 = 0x46;
const LUNAR_ORB: u16 = 53_695;
/// Weapons of which something is kept. There are less than a thousand.
const MOST_KNOWN: usize = 4_096;
const MOST_LINES: usize = 64;
/// After one work, before another one.
const PAUSE: Duration = Duration::from_secs(1);
/// What is shown in place of an option without a meaning.
const UNKNOWN: Perk = Perk { kind: u8::MAX, value: 0.0, of: 0, augment: 0, chance: 0.0 };

/// The light behind the perks that are picked.
const FRAMES: u32 = 27;
const FRAME: Duration = Duration::from_millis(150);

type Place = (u8, u8);

#[derive(Default)]
pub struct Masteries {
    known: BTreeMap<u16, WeaponSkill>,
    /// The weapon in the hand, its experience and whether one of its perks may be picked.
    held: Option<(Option<u16>, u32, bool)>,
    /// The one that is seen, and what was told of it.
    weapon: Option<u16>,
    about: String,
    chosen: Option<Place>,
    picks: Vec<Place>,
    offers: Vec<ShapedPerk>,
    question: Option<Question>,
    /// Until when a perk is not worked on again.
    busy: Option<Instant>,
    frame: u32,
    next_frame: Option<Instant>,
    sought: Option<String>,
    spells: Option<Rc<Spells>>,
    list: List,
    is_open: bool,
    is_stale: bool,
    /// The list or the weapon in the hand changed.
    has_learned: bool,
    means: Means,
    language: String,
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

fn taken(stage: &mut Stage, name: &str) -> Option<usize> {
    take(stage, name)?.number().map(|number| number as usize)
}

fn put(stage: &mut Stage, path: &str, value: Value) {
    if stage.value(path) != value {
        stage.change(path, value);
    }
}

fn thing(id: u16) -> Value {
    Value::map([("id", u32::from(id).into()), ("amount", 1_u32.into())])
}

impl Masteries {
    pub fn hear(&mut self, message: &Message) {
        match message {
            Message::Proficiency(news) => self.learn(news),
            Message::Closer { window: CloserWindow::Proficiency, things } => {
                let lines = things.first().map(|seen| seen.about.iter().take(MOST_LINES));
                let lines = lines.into_iter().flatten().map(|(name, value)| format!("{name}: {value}"));
                (self.about, self.is_stale) = (lines.collect::<Vec<_>>().join("\n"), true);
            }
            _ => {}
        }
    }

    fn learn(&mut self, news: &ProficiencyNews) {
        match news {
            ProficiencyNews::Held { weapon, experience, may_pick } => {
                self.held = Some((*weapon, *experience, *may_pick));
                if let Some(known) = weapon.and_then(|weapon| self.known.get_mut(&weapon)) {
                    known.experience = *experience;
                }
            }
            ProficiencyNews::Weapon(skill) => {
                if self.weapon == Some(skill.weapon) {
                    // What the player was changing stays.
                    let is_dirty = self.is_dirty();
                    if !is_dirty || self.picks.is_empty() {
                        self.picks.clone_from(&skill.picked);
                    }
                }
                if self.known.len() < MOST_KNOWN || self.known.contains_key(&skill.weapon) {
                    self.known.insert(skill.weapon, skill.clone());
                }
            }
            ProficiencyNews::Offers { weapon, offers } => {
                if self.weapon == Some(*weapon) {
                    self.offers.clone_from(offers);
                }
            }
        }
        (self.is_stale, self.has_learned) = (true, true);
    }

    pub fn close(&mut self, stage: &mut Stage) {
        *self = Self::default();
        for window in [WINDOW, SHAPE, RESHAPE, OPTIONS, QUESTION] {
            stage.change(window, Value::Nil);
            stage.close(window);
        }
        stage.change(CHOICE, Value::Nil);
    }

    /// When a perk can be worked on again, or the light behind them goes on.
    pub fn wake_at(&self) -> Option<Instant> {
        self.busy.into_iter().chain(self.next_frame).min()
    }

    fn light(&mut self, now: Instant, stage: &mut Stage) {
        if !self.is_open || self.picks.is_empty() {
            self.next_frame = None;
            return;
        }
        if self.next_frame.is_none_or(|next| next <= now) {
            self.frame = (self.frame + 1) % FRAMES;
            self.next_frame = Some(now + FRAME);
            put(stage, &format!("{DATA}.frame"), self.frame.into());
        }
    }

    /// What the chosen perk gives, and what it would give with the work that is pointed at.
    fn tell_shape(stage: &mut Stage) {
        if !stage.interface.is_open(SHAPE) {
            return;
        }
        let of = |path: &str| stage.text(&format!("{SHAPE}.{path}"));
        let pointed = [("refine", "refined"), ("maximise", "maximised")]
            .into_iter()
            .find(|(work, _)| stage.interface.is_pointed(&format!("#{SHAPE} .shape-{work}")));
        let after = pointed.map(|(_, after)| of(after)).unwrap_or_default();
        let text = format!("{}\n\n{after}", of("perk.about"));
        put(stage, &format!("{SHAPE}.text"), text.into());
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: Instant, game: &Game, stage: &mut Stage) -> Vec<Order> {
        let means = Means {
            can_edit: is_under(&game.state, "protected"),
            dust: game.state.resource(DUST),
            orbs: game.state.carried(LUNAR_ORB, None).into(),
        };
        if self.busy.is_some_and(|until| until <= now) {
            (self.busy, self.is_stale) = (None, true);
        }
        let mut is_new_language = false;
        if self.means != means || self.language != stage.interface.language() {
            is_new_language = self.language != stage.interface.language();
            (self.means, self.is_stale, self.has_learned) = (means, true, true);
            stage.interface.language().clone_into(&mut self.language);
        }
        let mut orders = Vec::new();
        if let Some(weapon) = taken(stage, "of") {
            // Without a number it is the one in the hand.
            let weapon = u16::try_from(weapon).ok().filter(|weapon| *weapon != 0);
            if !self.is_open {
                self.start(&mut orders, stage);
                stage.open_window(WINDOW);
            }
            if let Some(weapon) = weapon.or(self.held_weapon()) {
                self.choose(weapon, &mut orders, stage);
            }
        }
        match (stage.interface.is_open(WINDOW), self.is_open) {
            (true, false) => {
                self.start(&mut orders, stage);
                if let Some(weapon) = self.held_weapon() {
                    self.see(weapon, &mut orders);
                }
            }
            (false, true) => self.end(stage),
            _ => {}
        }
        if self.is_open {
            self.answer(&mut orders, now, stage);
            self.obey(&mut orders, now, game, stage);
            self.list.show(self.has_learned || is_new_language, &self.known, game, stage);
        }
        self.show(game, stage);
        self.light(now, stage);
        Self::tell_shape(stage);
        orders
    }

    fn held_weapon(&self) -> Option<u16> {
        self.held.and_then(|(weapon, ..)| weapon)
    }

    fn start(&mut self, orders: &mut Vec<Order>, stage: &mut Stage) {
        (self.is_open, self.is_stale, self.weapon, self.chosen) = (true, true, None, None);
        self.picks.clear();
        self.list.start(stage);
        orders.push(Order::Proficiency(ProficiencyRequest::ShowAll));
    }

    fn end(&mut self, stage: &mut Stage) {
        (self.is_open, self.weapon, self.chosen, self.question) = (false, None, None, None);
        self.offers.clear();
        for window in [SHAPE, RESHAPE, OPTIONS, QUESTION] {
            stage.close(window);
        }
    }

    /// Shows another weapon, after asking about what was changed in this one.
    fn choose(&mut self, weapon: u16, orders: &mut Vec<Order>, stage: &mut Stage) {
        if self.is_dirty() && self.weapon != Some(weapon) {
            self.ask(Question::Change(weapon), stage);
        } else {
            self.see(weapon, orders);
        }
    }

    fn see(&mut self, weapon: u16, orders: &mut Vec<Order>) {
        (self.weapon, self.chosen, self.is_stale) = (Some(weapon), None, true);
        self.about.clear();
        self.picks = self.known.get(&weapon).map(|skill| skill.picked.clone()).unwrap_or_default();
        orders.push(Order::LookCloserAtWeapon(weapon));
        orders.push(Order::Proficiency(ProficiencyRequest::Show(weapon)));
    }

    fn skill(&self) -> Option<&WeaponSkill> {
        self.known.get(&self.weapon?)
    }

    fn is_dirty(&self) -> bool {
        let picked = self.skill().map_or(&[][..], |skill| &skill.picked);
        self.picks.len() != picked.len() || self.picks.iter().any(|pick| !picked.contains(pick))
    }

    /// The perk that is chosen, when it was turned into another one.
    fn shaped(&self) -> Option<ShapedPerk> {
        let at = self.chosen?;
        self.skill()?.shaped.iter().find(|one| one.at == at).copied()
    }

    fn ask(&mut self, question: Question, stage: &mut Stage) {
        let spells = self.spells(stage);
        let value = question.told(&Words { interface: &stage.interface, spells: &spells });
        stage.change(QUESTION, value);
        stage.open_window(QUESTION);
        self.question = Some(question);
    }

    fn spells(&mut self, stage: &Stage) -> Rc<Spells> {
        self.spells.get_or_insert_with(|| open_spells(stage.root())).clone()
    }

    fn apply(&mut self) -> Option<Order> {
        let weapon = self.weapon.filter(|_| self.is_dirty())?;
        self.is_stale = true;
        Some(Order::Proficiency(ProficiencyRequest::Pick { weapon, perks: self.picks.clone() }))
    }

    /// Does what was answered to a question.
    fn answer(&mut self, orders: &mut Vec<Order>, now: Instant, stage: &mut Stage) {
        if self.question.is_some() && !stage.interface.is_open(QUESTION) {
            self.question = None;
        }
        let Some(answer) = take(stage, "answer") else { return };
        let Some(question) = self.question.take() else { return };
        stage.close(QUESTION);
        let has_agreed = answer == Value::from("yes");
        match question {
            Question::Close => {
                orders.extend(if has_agreed { self.apply() } else { None });
                stage.close(WINDOW);
                self.end(stage);
            }
            Question::Change(weapon) => {
                orders.extend(if has_agreed { self.apply() } else { None });
                self.see(weapon, orders);
            }
            Question::Work { weapon, perk, work, .. } if has_agreed => {
                if matches!(work, PerkWork::Take(_) | PerkWork::Clear) {
                    stage.close(RESHAPE);
                    self.offers.clear();
                }
                (self.busy, self.is_stale) = (Some(now + PAUSE), true);
                orders.push(Order::Proficiency(ProficiencyRequest::Work { weapon, perk, work }));
            }
            Question::Work { .. } => {}
        }
    }

    fn obey(&mut self, orders: &mut Vec<Order>, now: Instant, game: &Game, stage: &mut Stage) {
        if let Some(weapon) = taken(stage, "weapon").and_then(|weapon| u16::try_from(weapon).ok()) {
            self.choose(weapon, orders, stage);
        }
        let Some(weapon) = self.weapon else {
            if take(stage, "act") == Some("close".into()) {
                stage.close(WINDOW);
                self.end(stage);
            }
            return;
        };
        if let Some(at) = taken(stage, "perk").and_then(words::of_code) {
            self.choose_perk(at, game);
        }
        if let Some(number) = taken(stage, "take").and_then(|number| u8::try_from(number).ok())
            && let (Some(perk), true) = (self.chosen, usize::from(number) < self.offers.len())
        {
            self.ask(Question::Work { weapon, perk, work: PerkWork::Take(number), price: None }, stage);
        }
        let Some(act) = take(stage, "act") else { return };
        match act.to_string().as_str() {
            "ok" if self.is_dirty() => {
                orders.extend(self.apply());
                stage.close(WINDOW);
                self.end(stage);
            }
            "apply" => orders.extend(self.apply()),
            "reset" if self.means.can_edit => {
                self.picks.clear();
                self.is_stale = true;
            }
            "close" if self.is_dirty() => self.ask(Question::Close, stage),
            "close" => {
                stage.close(WINDOW);
                self.end(stage);
            }
            "modify" if self.shaped().is_some() => stage.open_window(SHAPE),
            "modify" => self.ask_work(PerkWork::Shape, now, game, stage),
            "refine" => self.ask_work(PerkWork::Refine, now, game, stage),
            "maximise" => self.ask_work(PerkWork::Maximise, now, game, stage),
            "reshape" => self.ask_work(PerkWork::Reshape, now, game, stage),
            "clear" => self.ask_work(PerkWork::Clear, now, game, stage),
            "options" => stage.open_window(OPTIONS),
            "keep" => {
                self.offers.clear();
                stage.close(RESHAPE);
            }
            _ => {}
        }
        self.is_stale = true;
    }

    /// Picks a perk of a level that was reached, in place of the other one.
    fn choose_perk(&mut self, at: Place, game: &Game) {
        let learned = |own: &Self| {
            let learned = Learned::of(own.weapon?, own.skill(), &game.appearances, &game.proficiencies)?;
            let has_perk = learned.tree.levels.get(usize::from(at.0))?.get(usize::from(at.1)).is_some();
            Some((has_perk, usize::from(at.0) < learned.level()))
        };
        let Some((true, is_reached)) = learned(self) else { return };
        (self.chosen, self.is_stale) = (Some(at), true);
        let had_one = self.skill().is_some_and(|skill| skill.picked.iter().any(|(level, _)| *level == at.0));
        if is_reached && (!had_one || self.means.can_edit) {
            self.picks.retain(|(level, _)| *level != at.0);
            self.picks.push(at);
            self.picks.sort_unstable();
        }
    }

    fn ask_work(&mut self, work: PerkWork, now: Instant, game: &Game, stage: &mut Stage) {
        let (Some(weapon), Some(perk)) = (self.weapon, self.chosen) else { return };
        if self.busy.is_some_and(|until| now < until) {
            return;
        }
        let spells = self.spells(stage);
        let words = Words { interface: &stage.interface, spells: &spells };
        let skill = self.skill();
        let (why, price) = match self.shaped() {
            Some(own) if work != PerkWork::Shape => {
                (words.why_no_work(work, own.rank, &self.means), shaping::cost(work, 0, own.rank))
            }
            None if work == PerkWork::Shape => {
                let learned = Learned::of(weapon, skill, &game.appearances, &game.proficiencies);
                let count = skill.map_or(0, |skill| skill.shaped.len());
                let why = words.why_not(learned.as_ref(), Some(perk), &self.means);
                (why, shaping::cost(work, count, 0))
            }
            _ => return,
        };
        if why.is_empty() {
            self.ask(Question::Work { weapon, perk, work, price }, stage);
        }
    }

    fn show(&mut self, game: &Game, stage: &mut Stage) {
        if !std::mem::take(&mut self.is_stale) && !std::mem::take(&mut self.has_learned) {
            return self.show_options(stage);
        }
        self.has_learned = false;
        let spells = self.spells(stage);
        put(stage, &format!("{DATA}.held"), self.told_held(game, &stage.interface));
        if !self.is_open {
            return;
        }
        let words = Words { interface: &stage.interface, spells: &spells };
        let parts = self.told(&words, game);
        let shaped = self.shaped();
        let shape = shaped.map(|own| words.shape(&own, &self.means, self.busy.is_some())).unwrap_or_default();
        let offered = shaped.filter(|own| self.offers.first().is_some_and(|offer| offer.at == own.at));
        let reshape = offered.map(|own| words.reshape(&own, &self.offers)).unwrap_or_default();
        for (name, value) in parts {
            put(stage, &format!("{DATA}.{name}"), value);
        }
        put(stage, SHAPE, shape);
        put(stage, RESHAPE, reshape);
        if shaped.is_none() {
            stage.close(SHAPE);
        }
        // Offers that were not answered are asked about when they come.
        match (offered.is_some(), stage.interface.is_open(RESHAPE)) {
            (true, false) => stage.open_window(RESHAPE),
            (false, true) => stage.close(RESHAPE),
            _ => {}
        }
        self.sought = None;
        self.show_options(stage);
    }

    /// Everything that a perk can become, while it is looked at.
    fn show_options(&mut self, stage: &mut Stage) {
        if !stage.interface.is_open(OPTIONS) {
            if self.sought.take().is_some() {
                stage.change(OPTIONS, Value::Nil);
                stage.change(&choice("option"), Value::Nil);
            }
            return;
        }
        let sought = stage.text(&choice("option"));
        if self.sought.as_ref() == Some(&sought) {
            return;
        }
        let spells = self.spells(stage);
        let rows = Words { interface: &stage.interface, spells: &spells }.options(&sought);
        stage.change(OPTIONS, Value::map([("rows", rows), ("dust", (self.means.dust as f64).into())]));
        self.sought = Some(sought);
    }
}
