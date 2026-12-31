// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::fmt;

const STEP: u32 = 0x9E37_79B9;
const ROUNDS: u32 = 32;

/// The key of one session, chosen by the client. Never written to a log.
#[derive(Clone, PartialEq, Eq)]
pub struct Key([u32; 4]);

impl fmt::Debug for Key {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Key(..)")
    }
}

impl Key {
    /// From random bytes.
    pub fn new(bytes: [u8; 16]) -> Self {
        let mut words = [0; 4];
        for (word, bytes) in words.iter_mut().zip(bytes.as_chunks().0) {
            *word = u32::from_le_bytes(*bytes);
        }
        Self(words)
    }

    pub(crate) fn words(&self) -> [u32; 4] {
        self.0
    }

    /// Hides whole blocks of 8 bytes.
    pub(crate) fn hide(&self, blocks: &mut [u8]) {
        each_block(blocks, |mut first, mut second| {
            for round in 0..ROUNDS {
                let sum = STEP.wrapping_mul(round);
                first = first.wrapping_add(self.mixed(second, sum, sum));
                let sum = sum.wrapping_add(STEP);
                second = second.wrapping_add(self.mixed(first, sum, sum >> 11));
            }
            (first, second)
        });
    }

    /// The opposite of [`Key::hide`].
    pub(crate) fn show(&self, blocks: &mut [u8]) {
        each_block(blocks, |mut first, mut second| {
            for round in (0..ROUNDS).rev() {
                let sum = STEP.wrapping_mul(round);
                let next = sum.wrapping_add(STEP);
                second = second.wrapping_sub(self.mixed(first, next, next >> 11));
                first = first.wrapping_sub(self.mixed(second, sum, sum));
            }
            (first, second)
        });
    }

    fn mixed(&self, half: u32, sum: u32, choice: u32) -> u32 {
        let [zero, one, two, three] = self.0;
        let word = match choice % 4 {
            0 => zero,
            1 => one,
            2 => two,
            _ => three,
        };
        ((half << 4) ^ (half >> 5)).wrapping_add(half) ^ sum.wrapping_add(word)
    }
}

fn each_block(blocks: &mut [u8], change: impl Fn(u32, u32) -> (u32, u32)) {
    for block in blocks.as_chunks_mut::<8>().0 {
        let both = u64::from_le_bytes(*block);
        let (first, second) = change(both as u32, (both >> 32) as u32);
        *block = (u64::from(second) << 32 | u64::from(first)).to_le_bytes();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The vector published with the algorithm: key 00 to 0f, text "ABCDEFGH". It is big-endian and the protocol is not.
    #[test]
    fn matches_the_published_vector() {
        let key = Key([0x0001_0203, 0x0405_0607, 0x0809_0A0B, 0x0C0D_0E0F]);
        let bytes = |first: u32, second: u32| [first.to_le_bytes(), second.to_le_bytes()].concat();
        let mut block = bytes(0x4142_4344, 0x4546_4748);
        key.hide(&mut block);
        assert_eq!(block, bytes(0x497D_F3D0, 0x7261_2CB5));
        key.show(&mut block);
        assert_eq!(block, bytes(0x4142_4344, 0x4546_4748));
    }
}
