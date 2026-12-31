// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

/// What the server says about an item besides its number. The files of the game decide it, so both sides must have
/// the same ones: with a difference the rest of the message is read wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ItemParts(u8);

impl ItemParts {
    /// How many there are, or which liquid.
    pub const AMOUNT: Self = Self(1);
    pub const CONTAINER: Self = Self(1 << 1);
    /// Someone standing on it.
    pub const PODIUM: Self = Self(1 << 2);
    pub const TIER: Self = Self(1 << 3);
    /// How long it still lasts.
    pub const TIME: Self = Self(1 << 4);
    pub const CHARGES: Self = Self(1 << 5);
    /// Something packed in it.
    pub const PACKED: Self = Self(1 << 6);

    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}
