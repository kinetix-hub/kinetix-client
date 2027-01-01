// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn start(code: u8) -> Output {
    Output::default().u8(code)
}

#[test]
fn the_market_tells_what_could_be_sold() {
    let out = start(0xF6).u8(3).u16(2).u16(100).u16(7).u16(102).u8(4).u16(1);
    let goods = vec![Stored { id: 100, tier: 0, amount: 7 }, Stored { id: 102, tier: 4, amount: 1 }];
    assert_eq!(one(out), Message::Market { own: 3, goods });
    assert_eq!(one(start(0xF7)), Message::MarketClosed);
    assert_eq!(one(start(0xDF).u8(1).u32(40).u32(25).u32(0)), Message::Coins { all: 40, transferable: 25 });
}

#[test]
fn each_page_tells_something_else_of_its_offers() {
    let id = OfferId { time: 9, number: 2 };
    let offer = |out: Output| out.u32(9).u16(2);
    let of = offer(start(0xF9).u8(3).u16(102).u8(1).u32(0).u32(1)).u16(5).u64(1_000_000_000_000).text("Ana");
    let sells = vec![Offer {
        id,
        item: 102,
        tier: 1,
        amount: 5,
        price: 1_000_000_000_000,
        by: "Ana".into(),
        ..Offer::default()
    }];
    assert_eq!(one(of), Message::Offers { page: OfferPage::Of { id: 102, tier: 1 }, buys: vec![], sells });

    let mine = Offer { id, item: 102, tier: 3, amount: 5, price: 6, ..Offer::default() };
    let own = offer(start(0xF9).u8(2).u32(1)).u16(102).u8(3).u16(5).u64(6).u32(0);
    assert_eq!(one(own), Message::Offers { page: OfferPage::Own, buys: vec![mine.clone()], sells: vec![] });
    let past = offer(start(0xF9).u8(1).u32(1)).u16(102).u8(3).u16(5).u64(6).u8(2).u32(0);
    let expired = Offer { end: OfferEnd::Expired, ..mine };
    assert_eq!(one(past), Message::Offers { page: OfferPage::History, buys: vec![expired], sells: vec![] });
}

#[test]
fn details_end_with_the_days() {
    let mut out = start(0xF8).u16(100);
    for number in 0..MARKET_TEXTS {
        out = out.text(if number == 1 { "7" } else { "" });
    }
    let out = out.u8(0).u8(1).u32(2).u64(30).u64(20).u64(10);
    let mut texts = vec![String::new(); MARKET_TEXTS];
    texts[1] = "7".into();
    let sold = vec![MarketDay { deals: 2, total: 30, highest: 20, lowest: 10 }];
    let details = MarketDetails { id: 100, tier: 0, texts, bought: vec![], sold };
    assert_eq!(one(out), Message::MarketDetails(Box::new(details)));
}
