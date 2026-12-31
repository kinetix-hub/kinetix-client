// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is let go over the buttons: spells from the window that lists them, and things of the game.

use kinetix_render::Point;
use kinetix_ui::Value;

use super::board::{Action, Button, Slot};
use super::{ActionBars, CARRIED, FAR, Reach, view, windows};
use crate::hands::Button as Mouse;
use crate::layouts::Layouts;
use crate::spell_list;
use crate::stage::Stage;

/// A spell under the button of the mouse.
pub struct Grabbed {
    spell: u16,
    at: Point,
    is_carried: bool,
}

impl ActionBars {
    pub(super) fn grab(&mut self, button: Mouse, stage: &Stage) {
        let spell = stage.interface.thing_under().and_then(|path| spell_list::spell_at(path, stage));
        let grabbed = spell.map(|spell| Grabbed { spell, at: self.pointer, is_carried: false });
        self.grabbed = grabbed.filter(|_| button == Mouse::Left);
    }

    /// Takes the spell along with the pointer.
    pub(super) fn drag(&mut self, stage: &mut Stage) {
        let at = self.pointer;
        let Some(grabbed) = &mut self.grabbed else { return };
        let is_far = (grabbed.at.x - at.x).hypot(grabbed.at.y - at.y) >= FAR;
        if !grabbed.is_carried && !is_far {
            return;
        }
        grabbed.is_carried = true;
        let icon = self.spells.get(grabbed.spell).and_then(|spell| spell.icon);
        let face =
            Value::map([("look", "full".into()), ("icon", icon.map_or(Value::Nil, |icon| u32::from(icon).into()))]);
        stage.interface.mark_receiver(true);
        self.show_carried(face, stage);
    }

    /// Whether a spell was being carried, and so the mouse was not for anything else.
    pub(super) fn drop_spell(&mut self, stage: &mut Stage, layouts: &Layouts) -> bool {
        let Some(grabbed) = self.grabbed.take().filter(|grabbed| grabbed.is_carried) else { return false };
        end_carrying(stage);
        let slot = self.under(stage).filter(|&slot| self.receives(slot));
        if let Some((slot, spell)) = slot.zip(self.spells.get(grabbed.spell)) {
            // ASSUMED(15.40): cast as the window of the spells offers at first, and without what some have to be told.
            let toward = view::towards(spell).first().copied().unwrap_or_default();
            self.board.put(slot, Action::say(&spell.words, true, toward));
            self.keep(layouts);
            self.is_stale = true;
        }
        true
    }

    /// Something was carried from the game and let go, maybe over a button.
    pub fn receive(&mut self, object: (u16, u8), reach: &Reach<'_>, stage: &mut Stage) {
        let Some(slot) = self.under(stage).filter(|&slot| self.receives(slot)) else { return };
        self.start_draft(windows::Kind::Object, slot, reach, stage);
        if let Some(draft) = &mut self.draft {
            draft.object = Some(object);
        }
    }

    /// A button that has many only receives something inside of it.
    fn receives(&self, slot: Slot) -> bool {
        let is_many = slot.part.is_none() && matches!(self.board.button(slot), Some(Button::Many(_)));
        !self.board.is_locked(slot) && !is_many
    }

    /// Whether what is carried can be let go where the pointer is.
    pub fn is_receiving(&self, stage: &Stage) -> bool {
        self.under(stage).is_some_and(|slot| self.receives(slot))
    }
}

pub fn end_carrying(stage: &mut Stage) {
    stage.interface.mark_receiver(false);
    stage.change(CARRIED, Value::Nil);
}
