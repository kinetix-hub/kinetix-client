// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the messages of windows that do not exist yet are made of. When a window starts to read its own, it leaves
//! this file.

use super::layout::Part::{
    self, All, Bytes, EachBit, Few, Figure, If, IfNumber, Item, Kind, Long, Many, ManyAnd, Text, Ware,
};

/// `None` when the message is not of a window. A page about a character, which has two numbers, is in `profile`.
pub(super) fn layout(code: u8) -> Option<&'static [Part]> {
    Some(match code {
        // The team finder, for who leads and for who looks for a team.
        0x2C => &[Kind(&[(&[0], &[TEAM, TEAM_GOAL, Many(&[Bytes(4), Text, Bytes(4)])])])],
        0x2D => &[Kind(&[(&[0], &[Many(&[Bytes(4), Text, TEAM, TEAM_GOAL, Bytes(1)])])])],
        // How hard a boss should be.
        0x2F => &[Kind(&[
            (&[0], &[Bytes(17), Text, Text, Text, Text, Text, Bytes(3), Text, Few(&[Text])]),
            (&[2], &[Bytes(3), Text, Few(&[Text])]),
        ])],
        0x5B => TASK_BOARD,
        0x5D => &[Few(&[Bytes(1), Item, Few(&[If(&[Text, Bytes(7)])])])],
        0x5F => WHEEL,
        // Bosses: how many are needed, the chosen ones and all of them.
        0x61 => &[Bytes(36)],
        0x62 => &[Bytes(12), BOSS_PLACE, BOSS_PLACE, BOSS_PLACE, If(&[Many(&[Bytes(5)])])],
        0x73 => &[Many(&[Bytes(11)])],
        0x74 => FRIENDS,
        0x76 => &[Kind(&[(&[0], &[Bytes(5), Few(&[SEEN])]), (&[1], &[Bytes(5), WORN])])],
        // These only close something.
        0x89 | 0xBC | 0xC9 | 0xE3 | 0xEC => &[],
        0x80 => CHARACTER_SALE,
        0x81 => &[Bytes(4), Text, Text],
        0x87 => FORGE,
        0x88 => &[Bytes(4), Few(&[Bytes(5), Text, Bytes(1)])],
        0x8A => &[Bytes(3), Ware, Ware, Kind(&[(&[2], &[Bytes(1)]), (&[4, 5, 6, 7, 8], &[Ware])])],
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
        0xC3 => &[Bytes(4), Kind(&[(&[1], &[Kind(&[(&[0], &[Bytes(1)])])]), (&[0, 2, 3, 4, 5, 6, 7], &[Bytes(1)])])],
        0xC4 => &[Bytes(6), Few(&[Bytes(2)]), Few(&[Bytes(5)])],
        0xC5 => &[Kind(&[(&[0], &[Bytes(2)]), (&[1], &[GEM])])],
        // The bestiary: classes, creatures of one and charms. A creature alone is in `beast`.
        0xD5 => &[Many(&[Text, Bytes(4)])],
        0xD6 => &[Text, Many(&[Bytes(3), If(&[Bytes(2)]), Bytes(2)]), Bytes(2)],
        0xD8 => &[Bytes(8), Few(&[Bytes(2), If(&[Bytes(6)])]), Bytes(1), Many(&[Bytes(3), If(&[Bytes(1)])])],
        // Daily reward.
        0xE2 => &[Bytes(6), If(&[Text]), Kind(&[(&[1], &[Bytes(2)]), (&[2], &[Bytes(6)])]), Bytes(2)],
        0xE4 => &[Few(&[REWARD, REWARD]), Few(&[Bytes(4)]), Bytes(2)],
        0xE5 => &[Few(&[Bytes(5), Text, Bytes(2)])],
        0xEB => &[
            Kind(&[
                (&[0], &[Bytes(1)]),
                (&[1], &[Bytes(1), Ware, Few(&[If(&[IMBUEMENT, Bytes(8)])])]),
                (&[2], &[Bytes(3)]),
            ]),
            Many(&[IMBUEMENT]),
            Long(&[Bytes(4)]),
        ],
        0xF4 => &[Few(&[Bytes(3), Text])],
        _ => return None,
    })
}

/// Levels, vocations, places and when it starts, and then what it is for.
const TEAM: Part = Bytes(13);
const TEAM_GOAL: Part = Kind(&[(&[1, 3], &[Bytes(2)]), (&[2], &[Bytes(4)])]);

/// Bounties, the tasks of the week and the shop.
const TASK_BOARD: &[Part] = &[Kind(&[
    (&[0], &[Few(&[Bytes(26)]), Bytes(24), Few(&[Bytes(5)]), Bytes(1)]),
    (&[1], &[Bytes(4), Few(&[Bytes(7)]), Few(&[Bytes(14)]), Bytes(26)]),
    (
        &[2],
        &[Few(&[
            Kind(&[
                (&[0, 1], &[Text, Text, Bytes(4)]),
                (&[2], &[Text, Text, Bytes(5)]),
                (&[3], &[Text, Text, Bytes(8)]),
                (&[4, 5], &[Bytes(2)]),
            ]),
            Bytes(5),
        ])],
    ),
])];

/// How good it is, and one more of its gifts for each step.
const GEM: Part = Kind(&[(&[0], &[Bytes(1)]), (&[1], &[Bytes(2)]), (&[2], &[Bytes(3)])]);
const WHEEL: &[Part] = &[
    Bytes(4),
    If(&[
        Bytes(6),
        // The points of each slice.
        Bytes(36 * 2),
        Many(&[Bytes(3)]),
        Bytes(3),
        EachBit(&[Bytes(2)]),
        Many(&[Bytes(3), GEM]),
        Few(&[Bytes(2)]),
        Few(&[Bytes(2)]),
    ]),
];

/// Closed, with what it needs, or open, with or without a boss.
const BOSS_PLACE: Part = Kind(&[(&[0], &[Bytes(4)]), (&[1], &[IfNumber(&[Bytes(14)])])]);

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

/// Something that is looked at closely, and a player with what is worn.
const SEEN: Part = All(&[Text, Item, Few(&[Bytes(2)]), Few(&[Text, Text])]);
const WORN: Part = All(&[Few(&[Bytes(1), SEEN]), Text, Figure, Few(&[Text, Text])]);

const CHARACTER_SALE: &[Part] = &[Kind(&[
    (&[0], &[Text, Bytes(3), Figure, Bytes(11), Few(&[Text, Bytes(1)])]),
    (&[1, 2], &[Many(&[Ware, Bytes(4)])]),
    (&[3], &[Few(&[Bytes(1), Text, Many(&[Bytes(2), Text])])]),
    (&[4], &[Bytes(2), Few(&[Text])]),
])];

const FORGE: &[Part] = {
    const FUSIONS: Part = Many(&[Few(&[Ware, Bytes(2)])]);
    const TRANSFERS: Part = Few(&[Many(&[Ware, Bytes(2)]), Many(&[Bytes(4)])]);
    &[FUSIONS, FUSIONS, TRANSFERS, TRANSFERS, Bytes(1)]
};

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

const IMBUEMENT: Part = All(&[Bytes(4), Text, Text, Bytes(7), Few(&[Bytes(2), Text, Bytes(2)]), Bytes(4)]);

/// Pages of the Cyclopedia about a character.
pub(super) fn profile(page: u8) -> &'static [Part] {
    const OWNED: Part = Many(&[Ware, Bytes(4)]);
    match page {
        0 => &[Text, Text, Bytes(2), Figure, Bytes(1), Text],
        1 => &[Bytes(62), Few(&[Bytes(9)]), Few(&[Bytes(3)]), Bytes(6)],
        3 => &[Bytes(4), Many(&[Bytes(4), Text])],
        4 => &[Bytes(4), Many(&[Bytes(4), Text, Bytes(1)])],
        5 => &[Bytes(4), Many(&[Bytes(6), If(&[Text, Text, Bytes(1)])])],
        6 => &[OWNED, OWNED, OWNED, OWNED, OWNED],
        // Outfits and mounts, with the colors, and familiars.
        7 => &[
            ManyAnd(&[Bytes(2), Text, Bytes(6)], &[Bytes(4)]),
            ManyAnd(&[Bytes(2), Text, Bytes(5)], &[Bytes(4)]),
            Many(&[Bytes(2), Text, Bytes(5)]),
        ],
        8 => &[
            Bytes(8),
            Few(&[Text, Bytes(1)]),
            Bytes(6),
            Few(&[Bytes(1)]),
            Few(&[Text, Bytes(1)]),
            Many(&[Bytes(2), Text, Bytes(1)]),
        ],
        9 => &[WORN],
        10 => &[If(&[Bytes(2), Text, Few(&[Bytes(4), Text])])],
        11 => &[Bytes(1), Few(&[Bytes(1), Text, Text, Bytes(2)])],
        // Attack, defence and the rest. Fractions take five bytes.
        13 => &[
            Bytes(29 * 5 + 13 * 2 + 12),
            Few(&[Bytes(6)]),
            Bytes(5),
            Many(&[Text, Bytes(5)]),
            Few(&[Bytes(6)]),
            Bytes(10),
            Few(&[Bytes(6)]),
            Bytes(18),
            Few(&[Bytes(11)]),
            Few(&[Bytes(11)]),
            Few(&[Bytes(11)]),
            Bytes(15),
            Few(&[Bytes(6)]),
        ],
        14 => &[Bytes(81), Few(&[Bytes(7)])],
        15 => &[
            Bytes(15 * 5 + 2),
            Few(&[Bytes(8)]),
            Few(&[Bytes(8)]),
            Few(&[Bytes(8)]),
            Few(&[Bytes(8)]),
            Few(&[Bytes(8)]),
        ],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use kinetix_core::ItemParts;

    use super::super::{Message, Reader};
    use crate::bytes::Output;

    /// 7 has tiers and the others are plain.
    fn types(id: u16) -> Option<ItemParts> {
        Some(if id == 7 { ItemParts::TIER } else { ItemParts::default() })
    }

    /// The message ends exactly where the layout says, and is not taken for a whole one without its last byte.
    fn is_whole(name: &str, message: Output) {
        let package = message.done();
        let read = |bytes| Reader::default().read(bytes, &types).collect::<Result<Vec<_>, _>>();
        assert!(matches!(read(&package).as_deref(), Ok([Message::Later(_)])), "{name}: {:?}", read(&package));
        assert!(read(&package[..package.len() - 1]).is_err(), "{name} cut short");
    }

    fn begin(code: u8) -> Output {
        Output::default().u8(code)
    }

    #[test]
    fn the_task_board_is_read_to_the_end() {
        let bounties = begin(0x5B).u8(0).u8(1).bytes(&[1; 26]).bytes(&[1; 24]).u8(2).bytes(&[1; 10]).u8(3);
        is_whole("bounties", bounties);
        let week = begin(0x5B).u8(1).u32(5).u8(1).bytes(&[1; 7]).u8(1).bytes(&[1; 14]).bytes(&[1; 26]);
        is_whole("week", week);
        let outfit = begin(0x5B).u8(2).u8(4).u8(2).text("a").text("").u32(9).u8(3).u32(50).u8(0);
        let house = outfit.u8(3).text("b").text("c").u32(1).u32(2).u32(50).u8(1);
        is_whole("shop", house.u8(5).u16(3).u32(100).u8(0).u8(7).u32(8).u8(0));
    }

    #[test]
    fn the_wheel_has_a_gem_for_each_mark() {
        is_whole("of someone who has none", begin(0x5F).u32(9).u8(0));
        let points = begin(0x5F).u32(9).u8(1).bytes(&[1; 6]).bytes(&[0; 72]).u16(1).bytes(&[1; 3]).bytes(&[1; 3]);
        let marks = points.u8(0b1010_0000).u16(5).u16(6);
        let gems = marks.u16(2).u16(5).u8(0).u8(0).u8(1).u16(6).u8(1).u8(2).bytes(&[1; 3]);
        is_whole("of the player", gems.u8(1).bytes(&[1; 2]).u8(0));
    }

    #[test]
    fn things_with_tiers_take_one_more_byte() {
        is_whole("forge", begin(0x8A).bytes(&[0, 0, 1]).u16(7).u8(1).u16(8).u8(2).u8(1));
    }

    #[test]
    fn a_character_is_told_page_by_page() {
        is_whole("nothing to see", begin(0xDA).u8(3).u8(1));
        is_whole("deaths", begin(0xDA).u8(3).u8(0).u32(1).u16(1).u32(5).text("a rat"));
        let outfits = begin(0xDA).u8(7).u8(0).u16(1).u16(128).text("Citizen").bytes(&[1; 6]).u32(0);
        is_whole("looks, with colors only for those there are", outfits.u16(0).u16(0));
        is_whole("badges of someone who hides them", begin(0xDA).u8(10).u8(0).u8(0));
    }

    #[test]
    fn a_creature_is_told_as_it_is_known() {
        let first = |stage| begin(0xD7).u16(21).text("Bird").u8(stage).bytes(&[1; 15]);
        is_whole("nothing", first(0));
        let loot =
            |stage| first(stage).bytes(&[1, 2]).u8(2).u16(0).bytes(&[1; 2]).u16(9).bytes(&[1; 2]).text("a").u8(0);
        is_whole("loot", loot(1));
        is_whole("strength", loot(2).bytes(&[1; 21]));
        is_whole("everything", loot(4).bytes(&[1; 21]).u8(1).bytes(&[1; 3]).u16(1).text("here"));
    }

    #[test]
    fn a_house_tells_what_goes_on_with_it() {
        let house = |state: u8| begin(0xC7).u16(1).u32(3).u8(1).u8(state);
        is_whole("without bids", house(0).text("").u8(0).u8(5));
        is_whole("with a bid and a limit", house(0).text("A").u8(1).u8(0).bytes(&[1; 12]).bytes(&[1; 8]));
        is_whole("of someone", house(2).text("A").u32(9).u8(0));
        is_whole("being left", house(4).text("A").u32(9).u8(1).bytes(&[0; 2]).u32(7).u8(0));
        let given = house(3).text("A").u32(9).u8(0).u32(7).text("B").u8(1).bytes(&[1; 8]).u8(1).bytes(&[9, 0]);
        is_whole("being given", given);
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
