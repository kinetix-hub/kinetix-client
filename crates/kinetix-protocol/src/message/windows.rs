// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the messages of windows that do not exist yet are made of. When a window starts to read its own, it leaves
//! this file.

use super::layout::Part::{self, Bytes, Few, Figure, Kind, Many, Text, Ware};

/// `None` when the message is not of a window.
pub(super) fn layout(code: u8) -> Option<&'static [Part]> {
    Some(match code {
        // These only close something.
        0xBC | 0xC9 => &[],
        0x80 => CHARACTER_SALE,
        0x81 => &[Bytes(4), Text, Text],
        0x98 => &[Bytes(5)],
        0x9D => &[Bytes(4)],
        0x9E => &[Few(&[Bytes(1)])],
        0xB0 => {
            const NAMES: Part = Many(&[Text]);
            &[Bytes(12), NAMES, NAMES, NAMES, Bytes(12), NAMES, NAMES, NAMES]
        }
        0xB6 => &[Bytes(2)],
        0xF4 => &[Few(&[Bytes(3), Text])],
        _ => return None,
    })
}

const CHARACTER_SALE: &[Part] = &[Kind(&[
    (&[0], &[Text, Bytes(3), Figure, Bytes(11), Few(&[Text, Bytes(1)])]),
    (&[1, 2], &[Many(&[Ware, Bytes(4)])]),
    (&[3], &[Few(&[Bytes(1), Text, Many(&[Bytes(2), Text])])]),
    (&[4], &[Bytes(2), Few(&[Text])]),
])];

#[cfg(test)]
mod tests {
    use kinetix_core::ItemParts;

    use super::super::Reader;

    /// 7 has tiers and the others are plain.
    fn types(id: u16) -> Option<ItemParts> {
        Some(if id == 7 { ItemParts::TIER } else { ItemParts::default() })
    }

    /// Garbage gives an error or messages, and always comes to an end.
    #[test]
    fn garbage_never_gets_stuck() {
        let mut seed = 0x2545_F491_u32;
        for round in 0..5_000_u32 {
            let mut package = vec![(round % 256) as u8];
            for _ in 0..round % 60 {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                // Small numbers go further than those of a list with thousands.
                package.push(if seed & 3 == 0 { (seed >> 8) as u8 } else { (seed >> 8) as u8 % 4 });
            }
            assert!(Reader::default().read(&package, &types).count() <= package.len());
        }
    }
}
