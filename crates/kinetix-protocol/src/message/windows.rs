// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the messages of windows that do not exist yet are made of. When a window starts to read its own, it leaves
//! this file.

use super::layout::Part::{self, Bytes, Few, Figure, If, Kind, Many, Text, Ware};

/// `None` when the message is not of a window.
pub(super) fn layout(code: u8) -> Option<&'static [Part]> {
    Some(match code {
        // The team finder, for who leads and for who looks for a team.
        0x2C => &[Kind(&[(&[0], &[TEAM, TEAM_GOAL, Many(&[Bytes(4), Text, Bytes(4)])])])],
        0x2D => &[Kind(&[(&[0], &[Many(&[Bytes(4), Text, TEAM, TEAM_GOAL, Bytes(1)])])])],
        0x74 => FRIENDS,
        // These only close something.
        0xBC | 0xC9 | 0xE3 => &[],
        0x80 => CHARACTER_SALE,
        0x81 => &[Bytes(4), Text, Text],
        0x98 => &[Bytes(5)],
        0x9D => &[Bytes(4)],
        0x9E => &[Few(&[Bytes(1)])],
        0xB0 => {
            const NAMES: Part = Many(&[Text]);
            &[Bytes(12), NAMES, NAMES, NAMES, Bytes(12), NAMES, NAMES, NAMES]
        }
        0xB1 => HIGHSCORES,
        0xB6 => &[Bytes(2)],
        0xBA => &[Many(&[Bytes(2)])],
        0xBB => &[Bytes(4), Few(&[Bytes(3)])],
        // A podium for a creature, or for a boss, which come with their looks.
        0xC2 => &[
            Figure,
            Bytes(2),
            Kind(&[(&[0], &[Many(&[Bytes(2)])]), (&[1], &[Many(&[Bytes(2), Text, Figure])])]),
            Bytes(11),
        ],
        // What came of a house: only a bid that was made tells whether it is the highest one.
        0xC4 => &[Bytes(6), Few(&[Bytes(2)]), Few(&[Bytes(5)])],
        // Daily reward.
        0xE2 => &[Bytes(6), If(&[Text]), Kind(&[(&[1], &[Bytes(2)]), (&[2], &[Bytes(6)])]), Bytes(2)],
        0xE4 => &[Few(&[REWARD, REWARD]), Few(&[Bytes(4)]), Bytes(2)],
        0xE5 => &[Few(&[Bytes(5), Text, Bytes(2)])],
        0xF4 => &[Few(&[Bytes(3), Text])],
        _ => return None,
    })
}

/// Levels, vocations, places and when it starts, and then what it is for.
const TEAM: Part = Bytes(13);
const TEAM_GOAL: Part = Kind(&[(&[1, 3], &[Bytes(2)]), (&[2], &[Bytes(4)])]);

const FRIENDS: &[Part] = &[Kind(&[
    (&[0], &[Kind(&[(&[1], &[Text])])]),
    (&[2], &[Many(&[Bytes(8), Text, Text, Text, Text, Bytes(2), Figure, Bytes(5)])]),
    (&[3], &[Many(&[Bytes(5), Text, Text, Text, Bytes(4)])]),
    (&[4], &[Many(&[Bytes(4), Text, Bytes(4)])]),
    (
        &[5],
        &[
            Bytes(6),
            If(&[Bytes(6), Text, Few(&[Bytes(4), Text])]),
            Few(&[Bytes(4), Text, Bytes(1), Text, Text, Text, Bytes(3), Figure]),
        ],
    ),
    (&[6], &[Few(&[Bytes(4), Text, Text, Bytes(2)])]),
    (&[8], &[Few(&[Bytes(4)])]),
])];

const CHARACTER_SALE: &[Part] = &[Kind(&[
    (&[0], &[Text, Bytes(3), Figure, Bytes(11), Few(&[Text, Bytes(1)])]),
    (&[1, 2], &[Many(&[Ware, Bytes(4)])]),
    (&[3], &[Few(&[Bytes(1), Text, Many(&[Bytes(2), Text])])]),
    (&[4], &[Bytes(2), Few(&[Text])]),
])];

const HIGHSCORES: &[Part] = &[Kind(&[(
    &[0],
    &[
        Few(&[Text]),
        Text,
        Few(&[Bytes(1)]),
        Bytes(1),
        Few(&[Bytes(4), Text]),
        Bytes(4),
        Few(&[Bytes(1), Text]),
        Bytes(5),
        Few(&[Bytes(4), Text, Text, Bytes(1), Text, Bytes(11)]),
        Bytes(7),
    ],
)])];

/// Things, prey cards, an experience boost or something that is only counted.
const REWARD: Part = Few(&[Kind(&[(&[1], &[Bytes(2), Text, Bytes(1)]), (&[2, 4], &[Bytes(1)]), (&[3], &[Bytes(4)])])]);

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
