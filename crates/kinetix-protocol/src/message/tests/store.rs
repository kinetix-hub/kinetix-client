// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn start(code: u8) -> Output {
    Output::default().u8(code)
}

fn store(out: Output) -> StoreNews {
    let Message::Store(news) = one(out) else { panic!("not of the store") };
    *news
}

/// A page with a product that cannot be bought in one amount and costs less in the other.
fn page(title: &str) -> Output {
    let page = start(0xFC).text(title).u32(8).u8(1).u8(1).text("G").text("").u16(1).text("No").u16(1);
    let refused = page.text("A").u8(2).u32(7).u16(1).u32(50).u8(0).u8(1).u8(1).u16(0).u8(1).u8(1);
    let sold = refused.u32(8).u16(5).u32(200).u8(1).u8(0).u8(2).u32(9).u32(250).u8(0);
    sold.u8(1)
        .u16(5)
        .u8(1)
        .text("G")
        .u16(3)
        .u32(99)
        .u8(1)
        .u16(1)
        .text("B")
        .u8(4)
        .u8(1)
        .u16(128)
        .u16(136)
        .u32(0x0403_0201)
}

#[test]
fn a_page_of_the_store_ends_as_its_title_says() {
    let StoreNews::Page(read) = store(page("Boosts")) else { panic!() };
    assert_eq!((read.marked, read.sorting, read.end), (8, 1, StoreEnd::Nothing));
    assert_eq!((read.groups, read.refusals), (vec!["G".to_owned()], vec!["No".to_owned()]));
    let refused = StoreAmount {
        offer: 7,
        count: 1,
        price: 50,
        refusals: Some(vec![0]),
        mark: StoreMark::New,
        takes_tokens: true,
        ..StoreAmount::default()
    };
    let mark = StoreMark::Sale { until: 9, usual_price: 250 };
    let sold = StoreAmount { offer: 8, count: 5, price: 200, in_transferable: true, mark, ..StoreAmount::default() };
    let both = StoreLook::Both { is_male: true, male: 128, female: 136, colors: [1, 2, 3, 4] };
    let product = StoreProduct {
        name: "A".into(),
        amounts: vec![refused, sold],
        look: StoreLook::Mount(5),
        can_be_tried: true,
        group: "G".into(),
        popularity: 3,
        new_until: 99,
        asks: true,
        contents: vec![("B".into(), both)],
    };
    assert_eq!(read.products, [product]);

    let StoreNews::Page(search) = store(page("Search").u8(1)) else { panic!() };
    assert_eq!(search.end, StoreEnd::Search { has_more: true });
    let StoreNews::Page(home) = store(page("Home").u8(1).text("image").u8(4).u32(6).bytes(&[0, 2]).u8(5)) else {
        panic!()
    };
    let opens = StoreLink { target: StoreTarget::Offer(6), sorting: 0, from: 2 };
    assert_eq!(home.end, StoreEnd::Home { banners: vec![StoreBanner { picture: "image".into(), opens }], seconds: 5 });
}

#[test]
fn the_button_and_the_sections_of_the_store() {
    assert_eq!(store(start(0x19).u8(1).u8(0)), StoreNews::Button { has_sale: true, has_new: false });
    let link = |target| StoreNews::ButtonOpens(StoreLink { target, sorting: 2, from: 3 });
    assert_eq!(store(start(0xA8).u8(4).u32(9).u8(2).u8(3)), link(StoreTarget::Offer(9)));
    assert_eq!(store(start(0xA8).u8(0).u8(2).u8(3)), link(StoreTarget::Home));
    let named = StoreTarget::Page { name: "A".into(), group: "B".into() };
    assert_eq!(store(start(0xA8).u8(2).text("A").text("B").u8(2).u8(3)), link(named));
    let sections = start(0xFB).u16(2).text("Extras").u8(1).u8(1).text("a.png").text("");
    let extras = StoreSection { name: "Extras".into(), mark: 1, icons: vec!["a.png".into()], inside: String::new() };
    let inside = StoreSection { name: "Services".into(), inside: "Extras".into(), ..StoreSection::default() };
    let sections = sections.text("Services").u8(0).u8(0).text("Extras");
    assert_eq!(store(sections), StoreNews::Sections(vec![extras, inside]));
}

#[test]
fn the_store_asks_before_it_is_paid() {
    let question = |question| StoreNews::Question { offer: 9, question };
    let ask = |kind| start(0xE1).u32(9).u8(0).u8(kind);
    assert_eq!(store(ask(1)), question(StoreQuestion::Name));
    assert_eq!(store(ask(3)), question(StoreQuestion::Hireling));
    assert_eq!(store(ask(6).text("Sure?")), question(StoreQuestion::Sure("Sure?".into())));
    let world = StoreWorld { name: "W".into(), is_locked: false, needs_premium: true, rules: 2 };
    let hindrances = [true, false, false, true, false];
    let asked = ask(2).u8(0).u8(1).text("W").bytes(&[0, 1, 2]).bytes(&[1, 0, 0, 1, 0]);
    assert_eq!(store(asked), question(StoreQuestion::World { worlds: vec![world], hindrances }));
    let sibling = StoreSibling { name: "N".into(), world: "W".into(), vocation: "Druid".into(), level: 300 };
    let asked = ask(4).u8(1).text("N").text("W").text("Druid").u16(300);
    assert_eq!(store(asked), question(StoreQuestion::Character(vec![sibling])));
    assert_eq!(store(start(0xDB).u32(4).u32(1)), StoreNews::HirelingName { offer: 4, hireling: 1 });
}

#[test]
fn what_was_paid_is_told_line_by_line() {
    let out = start(0xFD).u32(1).u32(3).u8(1).u32(7).u32(60).u8(1).u32((-50_i32).cast_unsigned()).u8(0).text("A").u8(1);
    let line =
        StoreLine { number: 7, time: 60, mode: 1, amount: -50, currency: 0, text: "A".into(), has_details: true };
    assert_eq!(store(out), StoreNews::History { page: 1, pages: 3, lines: vec![line] });

    let single = start(0xCB).u32(7).u8(0).u32(60).text("Sold").text("N").u32((-25_i32).cast_unsigned());
    let deal =
        StoreDeal::Single { time: 60, text: "Sold".into(), character: "N".into(), coins: -25, price: 40, gold: 1000 };
    assert_eq!(store(single.u64(40).u64(1000)), StoreNews::Deal { line: 7, deal });
    let parts = start(0xCB).u32(7).u8(1).text("N").u32(50).u32(25).u32(25).u64(40).u64(1000);
    let part = StorePart { time: 60, text: "Sold".into(), is_gold: true, amount: -1 };
    let deal = StoreDeal::InParts {
        character: "N".into(),
        coins: 50,
        sold: 25,
        standing: 25,
        price: 40,
        gold: 1000,
        parts: vec![part],
    };
    let parts = parts.u16(1).u32(60).text("Sold").u8(1).u64(u64::MAX);
    assert_eq!(store(parts), StoreNews::Deal { line: 7, deal });
}

#[test]
fn what_went_well_or_wrong_in_the_store() {
    let trouble = StoreNews::Trouble { about: StoreTrouble::Transfer, text: "No".into() };
    assert_eq!(store(start(0xE0).u8(3).text("No")), trouble);
    assert_eq!(store(start(0xFE).u8(0).text("Yes")), StoreNews::Bought("Yes".into()));
    assert_eq!(store(start(0xF2).u8(1)), StoreNews::CoinsKnown(true));
    assert_eq!(store(start(0xEA).u32(4).text("T")), StoreNews::Description { offer: 4, text: "T".into() });
    // A list that says it has more than what came does not take memory.
    let package = start(0xFB).u16(u16::MAX).done();
    assert!(Reader::default().read(&package, &|_| None).next().unwrap().is_err());
}
