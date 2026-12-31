// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

/// What a thing is, for whoever draws it. One bit each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flags(pub(crate) u32);

impl Flags {
    pub const GROUND: Self = Self(1);
    /// Everything that creatures walk over.
    pub const BELOW_CREATURES: Self = Self(0b1111);
    /// Borders of the ground.
    pub const CLIP: Self = Self(1 << 1);
    pub const BOTTOM: Self = Self(1 << 2);
    pub const TOP: Self = Self(1 << 3);
    pub const BLOCKS_SIGHT: Self = Self(1 << 4);
    pub const HANGS: Self = Self(1 << 5);
    pub const HOOK_SOUTH: Self = Self(1 << 6);
    pub const HOOK_EAST: Self = Self(1 << 7);
    /// Never hides the floors above it.
    pub const DONT_HIDE: Self = Self(1 << 8);
    /// Variations are amounts, not positions.
    pub const COUNTED: Self = Self(1 << 9);
    /// Variations are colors of liquids.
    pub const LIQUID: Self = Self(1 << 10);
    /// Nobody walks over it.
    pub const BLOCKS_WAY: Self = Self(1 << 11);
    /// Cannot be moved.
    pub const FIXED: Self = Self(1 << 12);
    /// Light goes through it.
    pub const TRANSLUCENT: Self = Self(1 << 13);
    /// A ground without holes, which hides the floor below.
    pub const FULL_GROUND: Self = Self(1 << 14);
    /// Of an outfit turned to the north, east, south and west: the second addon is drawn before the first.
    pub const SWAPS_ADDONS: [Self; 4] = [Self(1 << 15), Self(1 << 16), Self(1 << 17), Self(1 << 18)];

    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// Used before anything else on its tile.
    pub const FORCED_USE: Self = Self(1 << 19);
    /// Used with something else.
    pub const USED_WITH: Self = Self(1 << 20);
    /// Can be carried.
    pub const TAKEN: Self = Self(1 << 21);
    pub const ROTATES: Self = Self(1 << 22);
    /// Nobody looks at it: what is under it answers.
    pub const NOT_SEEN: Self = Self(1 << 23);
    /// A liquid on the ground.
    pub const POOL: Self = Self(1 << 24);
    pub const USABLE: Self = Self(1 << 25);
    /// Can be packed, or taken out of its pack.
    pub const PACKS: Self = Self(1 << 26);
    pub const UNPACKS: Self = Self(1 << 27);
    pub const CORPSE: Self = Self(1 << 28);
    /// Has a place of the body.
    pub const WORN: Self = Self(1 << 29);
    /// Nobody walks over it on the way to another place, as a fire.
    pub const AVOIDED: Self = Self(1 << 30);

    /// By the number of the field that says it.
    pub(crate) const fn from_field(number: u32) -> Self {
        match number {
            1 => Self::GROUND,
            2 => Self::CLIP,
            3 => Self::BOTTOM,
            4 => Self::TOP,
            6 => Self::COUNTED,
            7 => Self::USABLE,
            8 => Self::FORCED_USE,
            9 => Self::USED_WITH,
            12 => Self(1 << 10 | 1 << 24),
            // The other one is only of two things, that block who walks by itself.
            16 | 17 => Self::AVOIDED,
            18 => Self::TAKEN,
            19 => Self::LIQUID,
            13 => Self::BLOCKS_WAY,
            14 => Self::FIXED,
            15 => Self::BLOCKS_SIGHT,
            20 => Self::HANGS,
            22 => Self::ROTATES,
            24 => Self::DONT_HIDE,
            25 => Self::TRANSLUCENT,
            32 => Self::FULL_GROUND,
            33 => Self::NOT_SEEN,
            34 => Self::WORN,
            37 => Self::PACKS,
            38 => Self::UNPACKS,
            42 | 43 => Self::CORPSE,
            49 => Self(1 << 16),
            50 => Self(1 << 18),
            51 => Self(1 << 17),
            52 => Self(1 << 15),
            _ => Self(0),
        }
    }
}
