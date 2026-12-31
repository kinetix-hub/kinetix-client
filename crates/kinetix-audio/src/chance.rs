// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

/// Numbers that nobody can guess are not needed here, only ones that change.
pub struct Chance(u64);

impl Chance {
    pub fn new() -> Self {
        let mut seed = [0; 8];
        // Without the numbers of the system, the sounds only always vary in the same way.
        let _ = getrandom::fill(&mut seed);
        Self::with(u64::from_le_bytes(seed))
    }

    pub fn with(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// From one to the other, with both.
    pub fn between(&mut self, (least, most): (u64, u64)) -> u64 {
        least + self.next() % (most.saturating_sub(least) + 1)
    }

    pub fn part(&mut self, (least, most): (f32, f32)) -> f32 {
        least + (most - least) * (self.between((0, 1000)) as f32 / 1000.0)
    }

    pub fn one_of<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        let last = all.len().checked_sub(1)?;
        all.get(self.between((0, last as u64)) as usize).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_between_the_ends_and_change() {
        let mut chance = Chance::with(5);
        let numbers: Vec<_> = (0..200).map(|_| chance.between((3, 6))).collect();
        assert!((3..=6).all(|number| numbers.contains(&number)) && numbers.iter().all(|one| (3..=6).contains(one)));
        assert!((0..200).all(|_| (0.5..=1.5).contains(&chance.part((0.5, 1.5)))));
        assert_eq!((chance.one_of::<u8>(&[]), chance.one_of(&[4])), (None, Some(4)));
    }
}
