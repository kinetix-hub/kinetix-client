// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What happens when a button is pressed, by the mouse or by its key.

use std::time::Instant;

use kinetix_core::ItemParts;
use kinetix_protocol::{Aim, Order, Spot, Target};
use kinetix_ui::Value;
use winit::keyboard::KeyCode;

use super::board::{Action, Button, How, Slot, Toward};
use super::{ActionBars, Held, pace, view};
use crate::hands::{Aimed, Found, Hands, Reach};
use crate::stage::Stage;

const NO_TARGET: &str = "Invalid target.";
/// A place of the body that does not exist: the server looks for the thing in all that is carried.
const ANYWHERE: Spot = Spot::Worn(0);

impl ActionBars {
    /// While it is held, it goes on. A button with many actions does not.
    pub(super) fn hold(&mut self, slot: Slot, key: Option<KeyCode>) {
        if let Some(Button::One(action)) = self.board.button(slot) {
            self.held = Some(Held { slot, key, next: Instant::now() + pace(self.is_text(action)) });
        }
    }

    fn is_text(&self, action: &Action) -> bool {
        matches!(action, Action::Say { text, .. } if self.spells.find(text).is_none())
    }

    pub(super) fn repeat(&mut self, now: Instant, reach: &Reach<'_>, hands: &mut Hands, stage: &mut Stage) {
        let Some(mut held) = self.held.take() else { return };
        // The mouse has to be over it.
        if held.key.is_none() && self.under(stage) != Some(held.slot) {
            return;
        }
        let Some(action) = self.board.action(held.slot).cloned() else { return };
        // Something that waits is tried again as soon as it can be, and never twice in the same time.
        let wait = self.scene(reach, stage).wait(&action);
        held.next = match wait {
            Some(wait) => wait.until.max(now + pace(false) / 10),
            None => now + pace(self.is_text(&action)),
        };
        self.held = Some(held);
        // What only puts the crosshair in the hand is done once.
        if wait.is_none() && !hands.is_busy() {
            self.act(&action, reach, hands, stage);
        }
        // The mouse will not press it once more when it goes up.
        self.pressed = None;
    }

    pub(super) fn trigger(&mut self, slot: Slot, reach: &Reach<'_>, hands: &mut Hands, stage: &mut Stage) {
        let scene = self.scene(reach, stage);
        let Some(action) = scene.current(slot).cloned() else { return };
        // Of many, nothing is done while all of them wait. A single one is always asked for, and the server answers.
        if matches!(self.board.button(slot), Some(Button::Many(_))) && scene.wait(&action).is_some() {
            return;
        }
        self.act(&action, reach, hands, stage);
    }

    fn act(&mut self, action: &Action, reach: &Reach<'_>, hands: &mut Hands, stage: &mut Stage) {
        let is_done = match action {
            Action::Say { text, is_sent: false, .. } => {
                write_in_chat(text, stage);
                true
            }
            Action::Say { text, toward, .. } => {
                let aims = self.spells.find(text).map(|(spell, _)| (spell.is_aimed, spell.can_turn));
                match aims {
                    Some((is_aimed, can_turn)) => cast(text, (is_aimed, can_turn), *toward, reach, hands, stage),
                    None => {
                        self.said.push(text.clone());
                        true
                    }
                }
            }
            Action::Passive(_) => true,
            Action::Use { id, tier, how } => use_thing((*id, *tier), *how, reach, hands, stage),
        };
        if !is_done {
            hands.refusal = Some(NO_TARGET);
        }
    }
}

/// Returns false when there is nothing where it should go.
fn cast(
    words: &str,
    (is_aimed, can_turn): (bool, bool),
    toward: Toward,
    reach: &Reach<'_>,
    hands: &mut Hands,
    stage: &Stage,
) -> bool {
    let aim = match toward {
        _ if !is_aimed && !can_turn => Aim::Ahead,
        // Without another choice, a spell that needs a place asks for it.
        Toward::Ahead | Toward::Crosshair if is_aimed => {
            hands.aim(Aimed::Spell(words.to_owned()));
            return true;
        }
        Toward::Cursor => match hands.position_at_pointer(reach, stage) {
            Some(at) => Aim::Pointed(at),
            None => return false,
        },
        // Without anyone, it goes to the own character: the server decides it.
        Toward::Target => Aim::Target,
        Toward::Own if is_aimed => Aim::Own,
        Toward::Ahead | Toward::Crosshair | Toward::Own => Aim::Ahead,
    };
    hands.order(Order::Cast { words: words.to_owned(), aim });
    true
}

fn use_thing((id, tier): (u16, u8), how: How, reach: &Reach<'_>, hands: &mut Hands, stage: &Stage) -> bool {
    let what = Target { spot: ANYWHERE, id };
    let found = Found { target: what, creature: None, amount: 1 };
    let creature = match how {
        How::Equip | How::Smart => {
            // What is worn is asked for by what it became, and the server takes it off.
            let worn = view::worn_as(id, tier, how, reach.state, reach.files).map(|item| (item.id, item.tier));
            let (id, tier) = worn.unwrap_or((id, tier));
            let has_tier = reach.files.object(id).is_some_and(|object| object.parts.has(ItemParts::TIER));
            hands.order(Order::Equip { id, tier: has_tier.then_some(tier) });
            return true;
        }
        How::Use => {
            hands.order(Order::Use { what, window: reach.state.containers().free_window() });
            return true;
        }
        How::Crosshair => {
            hands.aim(Aimed::Thing(found));
            return true;
        }
        How::Cursor => return hands.use_at_pointer(found, reach, stage),
        How::Own => reach.state.greeting().map(|greeting| greeting.player),
        How::Target => reach.fight.attacked(),
    };
    if let Some(creature) = creature {
        hands.order(Order::UseOn { what, creature });
    }
    creature.is_some()
}

/// Leaves the text in the field of the chat, for the player to finish it.
fn write_in_chat(text: &str, stage: &mut Stage) {
    if stage.text("chat-input.mode") == "off" {
        stage.change("chat-input.mode", Value::Text("temporary".into()));
    }
    stage.change("chat-input.text", Value::Text(text.to_owned()));
}
