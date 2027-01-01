// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn start(kind: u8) -> Output {
    Output::default().u8(0xDD).u8(kind)
}

#[test]
fn what_is_known_of_the_world_comes_in_parts() {
    let place = at(100, 200, 7);
    let share = AreaShare { area: 24, grade: 1, percent: 40 };
    let dweller = |race, is_known, occurrence| Dweller { race, is_known, occurrence };
    let donated = Donated { area: 24, is_improved: true, gold: 6 };
    let all = [
        (
            start(1).u16(1).u16(24).u8(1).u8(40).u16(1).u16(28).u16(2).u16(29).u16(30),
            AtlasNews::Discovered { areas: vec![share], done: vec![28], left: vec![29, 30] },
        ),
        (position(start(2), place).u8(0), AtlasNews::Raid { at: place, is_on: true }),
        (position(start(2), place).u8(1), AtlasNews::Raid { at: place, is_on: false }),
        (start(3).u16(24).u8(1), AtlasNews::AreaRaids(24, 1)),
        (start(4).u16(28).u8(2), AtlasNews::SubareaRaids(28, 2)),
        (
            position(start(5).u16(28).u8(1).u8(7).u8(1), place).u8(1),
            AtlasNews::Points { subarea: 28, is_current: true, total: 7, found: vec![place] },
        ),
        (position(start(6), place).u8(1).u16(28), AtlasNews::Passage { at: place, subareas: vec![28] }),
        (
            start(7).u8(1).u16(28).u8(2).u16(21).u8(1).u8(1).u16(5).u8(0).u8(2),
            AtlasNews::Creatures(vec![(
                28,
                vec![dweller(21, true, Occurrence::Rare), dweller(5, false, Occurrence::Varying)],
            )]),
        ),
        (start(8).u16(21).u8(1), AtlasNews::Met { race: 21, is_known: true }),
        (start(9).u64(5).u8(1).u16(24).u8(1).u64(6), AtlasNews::Donations { price: 5, areas: vec![donated] }),
        (start(10).u16(28), AtlasNews::Here(28)),
        (start(11).u16(195), AtlasNews::Speed(195)),
    ];
    for (bytes, news) in all {
        assert_eq!(one(bytes), Message::Atlas(news));
    }
}

#[test]
fn an_unknown_kind_and_a_cut_list_are_refused() {
    assert!(read(&mut Reader::default(), &start(12).u16(1).done()).is_err());
    assert!(read(&mut Reader::default(), &start(1).u16(500).u16(1).done()).is_err());
}
