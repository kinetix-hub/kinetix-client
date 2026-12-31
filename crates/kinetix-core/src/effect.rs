// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

/// Who makes what is seen for a moment, so that the player can see less of some of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectSource {
    /// Also one that is not known: it is always seen.
    World,
    Own,
    OtherPlayer,
    Creature,
    /// A creature in the room of a boss.
    Boss,
}

impl EffectSource {
    /// As the server numbers them.
    pub fn of(number: u8) -> Self {
        match number {
            1 => Self::Own,
            2 => Self::OtherPlayer,
            3 => Self::Creature,
            4 => Self::Boss,
            _ => Self::World,
        }
    }
}
