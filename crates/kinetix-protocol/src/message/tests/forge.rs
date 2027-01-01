// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn news(package: Output) -> ForgeNews {
    let Message::Forge(news) = one(package) else { panic!("not the forge") };
    *news
}

#[test]
fn the_forge_tells_what_each_tier_costs() {
    let begun = Output::default().u8(0x86).u8(1).u8(4).u8(1).u8(0).u64(8_000_000);
    let told = news(begun.u8(1).u8(1).u8(9).u8(1).u8(0).u64(55).u8(1).u8(1).u64(65).u8(3));
    let prices = ForgePrices {
        classes: vec![(4, vec![(0, 8_000_000)])],
        cores: vec![(1, 9)],
        converged_fusions: vec![(0, 55)],
        converged_transfers: vec![(1, 65)],
        level: 3,
    };
    assert_eq!(told, ForgeNews::Prices(prices));
}

#[test]
fn the_forge_tells_what_can_be_used() {
    // 102 has tiers.
    let fusions = Output::default().u8(0x87).u16(1).u8(1).u16(102).u8(2).u16(3).u16(0);
    let transfers = fusions.u8(1).u16(1).u16(102).u8(2).u16(3).u16(1).u16(102).u16(5).u8(0);
    let thing = ForgeThing { id: 102, tier: 2, amount: 3 };
    let pair = ForgePair { givers: vec![thing], takers: vec![ForgeThing { id: 102, tier: 0, amount: 5 }] };
    let stock = ForgeStock { fusions: vec![vec![thing]], transfers: vec![pair], level: 7, ..ForgeStock::default() };
    assert_eq!(news(transfers.u8(7)), ForgeNews::Stock(stock));
    assert_eq!(news(Output::default().u8(0x89)), ForgeNews::Closed);
}

#[test]
fn what_came_of_it_says_what_luck_gave() {
    let begin = |luck: u8| Output::default().u8(0x8A).u8(0).u8(0).u8(1).u16(102).u8(1).u16(102).u8(2).u8(luck);
    let result = |luck| {
        let (before, after) = ((102, 1), (102, 2));
        ForgeNews::Result(ForgeResult { worked: true, before, after, luck, ..ForgeResult::default() })
    };
    assert_eq!(news(begin(0)), result(ForgeLuck::None));
    assert_eq!(news(begin(2).u8(1)), result(ForgeLuck::CoresKept(1)));
    assert_eq!(news(begin(5).u16(102).u8(1)), result(ForgeLuck::SecondKept(102, 1)));
    assert_eq!(news(begin(9)), result(ForgeLuck::DustRefilled));
    assert!(read(&mut Reader::default(), &Output::default().u8(0x8A).u8(2).done()).is_err());
}

#[test]
fn the_past_of_the_forge_comes_in_pages() {
    let begun = Output::default().u8(0x88).u16(1).u16(3).u8(1).u32(9).u8(2).text("Converted.");
    let deed = ForgeDeed { at: 9, kind: 2, text: "Converted.".into(), was_lucky: true };
    assert_eq!(news(begun.u8(1)), ForgeNews::Past(ForgePast { page: 1, pages: 3, deeds: vec![deed] }));
    // A length that is a lie.
    assert!(read(&mut Reader::default(), &Output::default().u8(0x88).u16(0).u16(1).u8(200).done()).is_err());
}
