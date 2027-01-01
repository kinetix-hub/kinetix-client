// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The preys of the character: the window where they are chosen, the questions before anything is paid, and the window at
//! the side that keeps them in sight.

mod question;
mod slot;
#[cfg(test)]
mod tests;
mod tracker;
mod words;

use std::time::Instant;

use kinetix_assets::Races;
use kinetix_protocol::{Message, Order, PreyBonus, PreyNews, PreyRenewal, PreyRequest, PreyState};
use kinetix_ui::{Interface, Value};
use winit::keyboard::KeyCode;

use crate::clock;
use crate::game::Game;
use crate::stage::Stage;
use question::Asked;
use slot::Slot;
use words::{PARTS, Part};

pub const WINDOW: &str = "prey";
const DATA: &str = "prey";
/// What the player does in the window.
const CHOICE: &str = "prey-choice";
const SLOTS: [&str; 3] = ["first", "second", "third"];
/// How the server numbers the wildcards, and the gold in the bank and with the character.
const WILDCARDS: u8 = 0x0A;
const GOLD: [u8; 2] = [0, 1];
const MINUTE: u64 = 60;
/// Separates, in the number of what was pressed, the slot and the creature.
const EACH: u32 = 1 << 16;

/// What things cost, and what there is to pay for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Money {
    gold: u64,
    cards: u64,
    list: u32,
    bonus: u8,
    any: u8,
}

impl Money {
    fn has_list(&self) -> bool {
        self.gold >= self.list.into()
    }

    fn has_bonus(&self) -> bool {
        self.cards >= self.bonus.into()
    }

    fn has_any(&self) -> bool {
        self.cards >= self.any.into()
    }

    /// Whether what a prey does by itself can be paid.
    fn has(&self, renewal: PreyRenewal) -> bool {
        match renewal {
            PreyRenewal::None => true,
            PreyRenewal::Bonus => self.has_bonus(),
            PreyRenewal::Lock => self.has_any(),
        }
    }
}

#[derive(Default)]
pub struct Preys {
    slots: [Option<Slot>; 3],
    money: Money,
    /// The server told what things cost, which it does before anything can be chosen.
    is_known: bool,
    /// Beginners have none.
    is_allowed: bool,
    asked: Option<Asked>,
    /// As the marks in the window have them, which may be older than what the server told. `None` before they are shown.
    renewals: [Option<PreyRenewal>; 3],
    /// Nothing is asked before this, which costs nothing.
    stopped: Option<Order>,
    is_open: bool,
    /// What the pointer was over when the explanation was written.
    pointed: Option<(usize, Part)>,
    is_stale: bool,
    wake_at: Option<Instant>,
}

/// Takes what was pressed, so that it is done only once.
fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    let path = format!("{CHOICE}.{name}");
    let value = stage.value(&path);
    if value == Value::Nil {
        return None;
    }
    stage.change(&path, Value::Nil);
    Some(value)
}

fn taken(stage: &mut Stage, name: &str) -> Option<u32> {
    take(stage, name)?.number().map(|number| number as u32)
}

fn put(stage: &mut Stage, path: &str, value: Value) {
    if stage.value(path) != value {
        stage.change(path, value);
    }
}

fn amount(amount: u64) -> Value {
    Value::Number(amount as f64)
}

/// How much is left of a time, in the words of the window.
fn left(seconds: u32, interface: &Interface) -> String {
    if u64::from(seconds) < MINUTE { interface.translate("prey.last-minute", &[]) } else { clock::hours(seconds) }
}

/// Its name in the files, and in the language.
fn bonus_name(bonus: Option<&PreyBonus>) -> &'static str {
    // ASSUMED(15.40): another number is shown as no bonus. The official client has only these four and none.
    match bonus.map(|bonus| bonus.kind) {
        Some(0) => "damage-boost",
        Some(1) => "damage-reduction",
        Some(2) => "improved-xp",
        Some(3) => "improved-loot",
        _ => "none",
    }
}

impl Preys {
    /// The arrows go through the creatures while the pointer is over their list. Returns whether the key was for it.
    pub fn key(code: KeyCode, stage: &mut Stage) -> bool {
        let steps = match code {
            KeyCode::ArrowUp => -1.0,
            KeyCode::ArrowDown => 1.0,
            _ => return false,
        };
        if !stage.interface.is_open(WINDOW) {
            return false;
        }
        let over = |slot: &usize| stage.interface.is_pointed(&format!("#prey .{} .prey-names", name_of(*slot)));
        let Some(slot) = (0..SLOTS.len()).find(over) else { return false };
        let path = format!("{CHOICE}.steps.{}", name_of(slot));
        let before = stage.number(&path).unwrap_or_default();
        stage.change(&path, (before + steps).into());
        true
    }

    pub fn hear(&mut self, message: &Message, now: Instant) {
        match message {
            Message::Standing(standing) => self.is_allowed = standing.has_prey,
            Message::Prey(news) => {
                self.is_stale = true;
                match &**news {
                    PreyNews::Slot(prey) => {
                        // A server that tells of more than there are is not followed.
                        if let Some(slot) = self.slots.get_mut(usize::from(prey.slot)) {
                            *slot = Some(Slot::told(prey, slot.take(), now));
                        }
                    }
                    PreyNews::Left { slot, seconds } => {
                        let slot = self.slots.get_mut(usize::from(*slot)).and_then(Option::as_mut);
                        if let Some(PreyState::Active { left, .. }) = slot.map(|slot| &mut slot.state) {
                            *left = *seconds;
                        }
                    }
                    PreyNews::Prices { list, bonus, any } => {
                        (self.money.list, self.money.bonus, self.money.any) = (*list, *bonus, *any);
                        self.is_known = true;
                    }
                }
            }
            _ => {}
        }
    }

    pub fn close(&mut self, stage: &mut Stage) {
        *self = Self::default();
        for path in [DATA, CHOICE, tracker::DATA] {
            stage.change(path, Value::Nil);
        }
        for window in [WINDOW, question::WINDOW] {
            stage.close(window);
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.wake_at
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: Instant, game: &Game, stage: &mut Stage) -> Vec<Order> {
        self.follow_window(stage);
        let gold = GOLD.into_iter().map(|kind| game.state.resource(kind)).fold(0, u64::saturating_add);
        let money = Money { gold, cards: game.state.resource(WILDCARDS), ..self.money };
        if std::mem::replace(&mut self.money, money) != money || self.wake_at.is_some_and(|at| at <= now) {
            self.is_stale = true;
        }
        let mut orders = Vec::new();
        if self.is_open {
            orders.extend(self.obey(now, &game.races, stage));
        }
        orders.extend(self.follow_question(stage));
        let is_seen = self.is_open || stage.interface.is_open(tracker::WINDOW);
        if !is_seen {
            // It is made again when one of the windows opens.
            (self.is_stale, self.wake_at) = (true, None);
            return orders;
        }
        let is_stale = std::mem::take(&mut self.is_stale);
        if is_stale {
            self.show(now, &game.races, stage);
            tracker::show(&self.slots, self.money, stage);
        }
        if self.is_open {
            self.explain(is_stale, now, &game.races, stage);
        }
        orders
    }

    fn follow_window(&mut self, stage: &mut Stage) {
        let is_open = stage.interface.is_open(WINDOW);
        if std::mem::replace(&mut self.is_open, is_open) == is_open {
            return;
        }
        self.is_stale = true;
        if !is_open {
            stage.change(CHOICE, Value::Nil);
            self.slots.iter_mut().flatten().for_each(Slot::forget);
        } else if !self.is_allowed || !self.is_known {
            self.is_open = false;
            stage.close(WINDOW);
            question::tell(if self.is_allowed { "not-loaded" } else { "not-yet" }, stage);
        }
    }

    fn obey(&mut self, now: Instant, races: &Races, stage: &mut Stage) -> Vec<Order> {
        for (number, slot) in self.slots.iter_mut().enumerate() {
            let Some(slot) = slot else { continue };
            let filter = stage.text(&format!("{CHOICE}.filter.{}", name_of(number)));
            self.is_stale |= slot.search(&filter);
            if let Some(steps) = take(stage, &format!("steps.{}", name_of(number))).and_then(|steps| steps.number()) {
                slot.step(steps as isize, races);
                self.is_stale = true;
            }
        }
        if let Some(picked) = taken(stage, "picked") {
            let (slot, creature) = (picked / EACH, picked % EACH);
            if let Some(slot) = self.slots.get_mut(slot as usize).and_then(Option::as_mut) {
                slot.pick(creature as u16);
                self.is_stale = true;
            }
        }
        for (wanted, request) in [("list", PreyRequest::List), ("any", PreyRequest::Any), ("bonus", PreyRequest::Bonus)]
        {
            if let Some(number) = taken(stage, wanted) {
                self.ask(number, request, now, stage);
            }
        }
        for ((number, name), shown) in (0_u32..).zip(SLOTS).zip(self.renewals) {
            let Some(shown) = shown else { continue };
            for (mark, own) in [("renews-bonus", PreyRenewal::Bonus), ("renews-lock", PreyRenewal::Lock)] {
                let (path, was_marked) = (format!("{DATA}.{name}.{mark}"), shown == own);
                let value = stage.value(&path);
                if value == Value::Nil || value == Value::from(was_marked) {
                    continue;
                }
                // The mark only changes when the server says so.
                stage.change(&path, was_marked.into());
                let wanted = if was_marked { PreyRenewal::None } else { own };
                self.ask(number, PreyRequest::Renew(wanted), now, stage);
            }
        }
        let confirmed = taken(stage, "confirm").and_then(|number| {
            let request = self.slots.get(number as usize)?.as_ref()?.confirmed()?;
            Some(Order::Prey { slot: number as u8, request })
        });
        confirmed.into_iter().chain(self.stopped.take()).collect()
    }

    fn ask(&mut self, number: u32, request: PreyRequest, now: Instant, stage: &mut Stage) {
        let Some(slot) = self.slots.get(number as usize).and_then(Option::as_ref) else { return };
        let asked = Asked { slot: number as u8, request };
        match question::about(request, slot.is_free(now), self.money) {
            // To stop is free.
            None => self.stopped = Some(Order::Prey { slot: asked.slot, request }),
            Some(about) => {
                question::open(about, request, self.money, stage);
                self.asked = about.can_be_done().then_some(asked);
            }
        }
    }

    fn follow_question(&mut self, stage: &mut Stage) -> Option<Order> {
        let is_agreed = take(stage, "agreed").is_some();
        self.asked?;
        if !stage.interface.is_open(question::WINDOW) {
            self.asked = None;
            return None;
        }
        if !is_agreed {
            return None;
        }
        stage.close(question::WINDOW);
        let Asked { slot, request } = self.asked.take()?;
        Some(Order::Prey { slot, request })
    }

    fn show(&mut self, now: Instant, races: &Races, stage: &mut Stage) {
        self.wake_at = None;
        for (number, name) in SLOTS.iter().enumerate() {
            let slot = self.slots.get(number).and_then(Option::as_ref);
            let value = slot.map_or(Value::Nil, |slot| slot.shown(number, now, races, self.money, &stage.interface));
            put(stage, &format!("{DATA}.{name}"), value);
            if let Some(shown) = self.renewals.get_mut(number) {
                *shown = slot.map(|slot| slot.renewal);
            }
            let next = slot.and_then(|slot| slot.next_change(now));
            self.wake_at = self.wake_at.into_iter().chain(next).min();
        }
        let Money { gold, cards, list, bonus, any } = self.money;
        let prices = [
            ("gold", amount(gold)),
            ("cards", amount(cards)),
            ("list", amount(list.into())),
            ("bonus", amount(bonus.into())),
            ("any", amount(any.into())),
            ("short-of-bonus", (!self.money.has_bonus()).into()),
            ("short-of-any", (!self.money.has_any()).into()),
        ];
        put(stage, &format!("{DATA}.money"), Value::map(prices));
    }

    /// Writes below the preys what the pointer is over.
    fn explain(&mut self, is_stale: bool, now: Instant, races: &Races, stage: &mut Stage) {
        let over = |slot: usize, part: &str| stage.interface.is_pointed(&format!("#prey .{} .{part}", name_of(slot)));
        let slot = (0..SLOTS.len()).find(|slot| stage.interface.is_pointed(&format!("#prey .{}", name_of(*slot))));
        let pointed = slot.and_then(|slot| {
            let (_, part) = PARTS.iter().find(|(name, _)| over(slot, name))?;
            Some((slot, *part))
        });
        if std::mem::replace(&mut self.pointed, pointed) == pointed && !is_stale {
            return;
        }
        let words = pointed.and_then(|(slot, part)| {
            let slot = self.slots.get(slot)?.as_ref()?;
            Some(words::of(part, slot, now, races, self.money, &stage.interface))
        });
        let words = words.unwrap_or_default().into_iter();
        let lines = words.map(|(kind, text)| Value::map([("kind", kind.into()), ("text", text.into())]));
        put(stage, &format!("{DATA}.words"), Value::List(lines.collect()));
    }
}

fn name_of(slot: usize) -> &'static str {
    SLOTS.get(slot).copied().unwrap_or_default()
}

/// The same number with a slot in it, for what is pressed.
fn key(slot: usize, creature: u16) -> Value {
    (slot as u32 * EACH + u32::from(creature)).into()
}
