// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

/// Who makes a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundSource {
    World,
    Own,
    OtherPlayer,
    Creature,
}

impl SoundSource {
    /// As the server numbers them.
    pub fn of(number: u8) -> Self {
        match number {
            1 => Self::Own,
            2 => Self::OtherPlayer,
            // The fourth is a boss.
            3 | 4 => Self::Creature,
            // ASSUMED(15.40): one that is not known is heard as the ones of the world, because only its place is wrong.
            _ => Self::World,
        }
    }
}
