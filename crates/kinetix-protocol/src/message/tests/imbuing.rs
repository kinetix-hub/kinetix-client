// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn written(output: Output, number: u32) -> Output {
    let begun = output.u32(number).text("Strike").text("Raises it.").u8(2).u16(7).u32(72_000);
    begun.u8(1).u16(100).text("fang").u16(20).u32(200_000)
}

fn strike(number: u32) -> Imbuement {
    Imbuement {
        number,
        name: "Strike".into(),
        about: "Raises it.".into(),
        strength: 2,
        icon: 7,
        seconds: 72_000,
        ingredients: vec![Ingredient { id: 100, name: "fang".into(), amount: 20 }],
        price: 200_000,
    }
}

fn shrine(package: Output) -> Shrine {
    let Message::Shrine(shrine) = one(package) else { panic!("not the shrine") };
    *shrine
}

#[test]
fn the_shrine_tells_what_lies_on_it_and_what_can_be_done() {
    let begin = |kind: u8| Output::default().u8(0xEB).u8(kind).u8(1);
    let end = |output: Output| written(output.u16(1), 24).u32(1).u16(100).u16(12);
    let nothing = shrine(begin(0).u16(0).u32(0));
    assert_eq!(nothing, Shrine { has_blank_scroll: true, ..Shrine::default() });

    // 102 has tiers and 100 does not.
    let places = |output: Output| written(output.u8(2).u8(1), 23).u32(3_600).u32(15_000).u8(0);
    let imbued = Imbued { imbuement: strike(23), left: 3_600, removal: 15_000 };
    for (id, tier, begun) in [(102, 3, begin(1).u16(102).u8(3)), (100, 0, begin(1).u16(100))] {
        let shrine = shrine(end(places(begun)));
        assert_eq!(shrine.lies, OnShrine::Thing { id, tier, places: vec![Some(imbued.clone()), None] });
        assert_eq!((shrine.offers, shrine.owned), (vec![strike(24)], vec![(100, 12)]));
    }
    assert_eq!(shrine(end(begin(2).u8(1).u8(0))).lies, OnShrine::Scroll { has_room: true });
    assert!(read(&mut Reader::default(), &begin(3).done()).is_err());
    // A length that is a lie.
    assert!(read(&mut Reader::default(), &begin(0).u16(0).u32(u32::MAX).done()).is_err());
    assert_eq!(one(Output::default().u8(0xEC)), Message::ShrineClosed);
}

#[test]
fn what_is_worn_tells_how_long_its_magic_lasts() {
    let package = Output::default().u8(0x5D).u8(1).u8(4).u16(100).u8(2);
    let worn = one(package.u8(1).text("Strike").u16(7).u32(3_600).u8(1).u8(0));
    let lasting = Lasting { name: "Strike".into(), icon: 7, left: 3_600, runs: true };
    let item = Item { id: 100, ..Item::default() };
    assert_eq!(
        worn,
        Message::WornImbuements(vec![WornImbuements { slot: 4, item, places: vec![Some(lasting), None] }])
    );
}

#[test]
fn an_outcome_brings_a_number_when_it_is_of_some_kinds() {
    let outcome = |kind: u8| Output::default().u8(0xED).u8(kind).text("Done");
    let said = |kind, value| Message::Outcome { kind, text: "Done".into(), value };
    assert_eq!(one(outcome(1)), said(1, 0));
    assert_eq!(one(outcome(0x50).u32(900)), said(0x50, 900));
    assert_eq!(one(outcome(0x5A).u8(9)), said(0x5A, 9));
}
