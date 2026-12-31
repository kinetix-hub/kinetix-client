// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Taking what the creatures left: which buttons of the mouse do it, and on what.

use kinetix_assets::Flags;
use kinetix_core::ItemParts;
use kinetix_protocol::Order;

use super::preset::{Held, Press};
use super::{Found, Hands, Place, Reach};
use crate::stage::Stage;

const WITH_OTHERS: &str = "options.quick-loot";
/// Which button does it in the classic way.
const BUTTON: &str = "options.loot-button";
/// The chest with what was won from the bosses.
const REWARD_CHEST: u16 = 19250;

/// What a press does to a corpse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taking {
    /// Loots the corpse of the tile, whatever is over it.
    Any,
    /// Loots it only when it is what one would use there.
    Top,
    /// Only opens it, when the press that usually does it loots.
    Open,
}

/// `None` when this press has nothing to do with corpses.
pub fn taking(preset: &str, button: &str, press: Press, held: Held) -> Option<Taking> {
    let Held { shift, ctrl, alt } = held;
    if ctrl {
        return None;
    }
    match (preset, press) {
        ("smart", Press::Left) if alt && !shift => Some(Taking::Any),
        ("regular", Press::Right) if shift && !alt => Some(Taking::Any),
        ("classic", _) if alt => None,
        ("classic", Press::Right) => match (button, shift) {
            ("shift-right", true) => Some(Taking::Any),
            ("right", false) => Some(Taking::Top),
            // ASSUMED(15.40): so that a corpse can still be opened, as in the OTClient.
            ("right", true) => Some(Taking::Open),
            _ => None,
        },
        ("classic", Press::Left) if button == "left" && !shift => Some(Taking::Top),
        _ => None,
    }
}

impl Reach<'_> {
    pub(super) fn is_corpse(&self, found: Found) -> bool {
        self.object(found)
            .is_some_and(|object| object.flags.has(Flags::CORPSE) && object.parts.has(ItemParts::CONTAINER))
    }

    /// Whether what is there came from a corpse that is open.
    pub(super) fn is_in_corpse(&self, place: Place) -> bool {
        let Place::Inside(container, Some(_)) = place else { return false };
        let of = self.state.containers().get(container).and_then(|container| self.files.object(container.item.id));
        of.is_some_and(|object| object.flags.has(Flags::CORPSE))
    }

    pub(super) fn is_reward_chest(&self, found: Found) -> bool {
        found.target.id == REWARD_CHEST
    }
}

/// Also the corpses around it, when the player wants so.
pub fn loot(corpse: Found, stage: &Stage) -> Order {
    Order::Loot { what: corpse.target, with_others: stage.is_true(WITH_OTHERS) }
}

impl Hands {
    /// Does what a press does to a corpse. Returns false when it is for something else.
    pub(super) fn take_loot(
        &mut self,
        preset: &str,
        press: Press,
        place: Place,
        reach: &Reach<'_>,
        stage: &Stage,
    ) -> bool {
        let Place::Tile(at) = place else { return false };
        let Some(taking) = taking(preset, &stage.text(BUTTON), press, self.held) else { return false };
        // Who is there comes before the things.
        if reach.someone(place).is_some() {
            return false;
        }
        let corpse = match taking {
            Taking::Any => reach.pile(at).corpse(),
            Taking::Top | Taking::Open => reach.to_use(place),
        };
        let Some(corpse) = corpse.filter(|&found| reach.is_corpse(found)) else { return false };
        if taking == Taking::Open {
            self.use_it(corpse, reach);
        } else {
            self.orders.push(loot(corpse, stage));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corpse_is_looted_as_the_help_of_the_options_says() {
        let none = Held::default();
        let (shift, alt) = (Held { shift: true, ..none }, Held { alt: true, ..none });
        let (left, right) = (Press::Left, Press::Right);
        let classic = |button, press, held| taking("classic", button, press, held);
        assert_eq!(taking("smart", "right", left, alt), Some(Taking::Any));
        assert_eq!(taking("smart", "right", left, none), None);
        assert_eq!(taking("regular", "right", right, shift), Some(Taking::Any));
        assert_eq!(taking("regular", "right", left, shift), None);
        assert_eq!(classic("right", right, none), Some(Taking::Top));
        assert_eq!(classic("right", right, shift), Some(Taking::Open));
        assert_eq!(classic("shift-right", right, none), None);
        assert_eq!(classic("shift-right", right, shift), Some(Taking::Any));
        assert_eq!(classic("left", left, none), Some(Taking::Top));
        assert_eq!(classic("left", right, none), None);
        for held in [alt, Held { ctrl: true, ..none }] {
            assert_eq!(classic("right", right, held), None);
        }
    }
}
