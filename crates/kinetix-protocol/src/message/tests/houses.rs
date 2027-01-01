// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn news(package: Output) -> HouseNews {
    let Message::Houses(news) = one(package) else { panic!("not about houses") };
    *news
}

/// How the only house of a list is.
fn state(rest: impl FnOnce(Output) -> Output) -> HouseState {
    let HouseNews::Listed(houses) = news(rest(Output::default().u8(0xC7).u16(1).u32(3).u8(1))) else {
        panic!("not a list")
    };
    let [HouseListing { house: 3, is_rentable: true, state }] = houses.as_slice() else { panic!("not the house") };
    state.clone()
}

#[test]
fn an_auction_says_who_pays_more() {
    let nobody = state(|out| out.u8(0).text("").u8(0).u8(5));
    assert_eq!(nobody, HouseState::Auctioned { best: None, limit: None, refusal: 5 });
    let own = state(|out| out.u8(0).text("A").u8(1).u8(0).u32(9).u64(70).u64(100));
    let best = Some(BestBid { by: "A".into(), ends_at: 9, price: 70 });
    assert_eq!(own, HouseState::Auctioned { best, limit: Some(100), refusal: 0 });
    assert_eq!(state(|out| out.u8(1)), HouseState::Empty);
}

#[test]
fn a_rented_house_says_what_its_owner_plans() {
    let tenancy = |own| Tenancy { owner: "A".into(), paid_until: 9, own };
    let of_someone = state(|out| out.u8(2).text("A").u32(9).u8(0));
    assert_eq!(of_someone, HouseState::Rented(tenancy(None), HousePlans::Stay));
    let leaving = state(|out| out.u8(4).text("A").u32(9).u8(1).u8(2).u8(3).u32(7).u8(4));
    let plans = HousePlans::Leave { date: 7, refusal: Some(4) };
    assert_eq!(leaving, HouseState::Rented(tenancy(Some((2, 3))), plans));
    let offered = state(|out| out.u8(3).text("A").u32(9).u8(0).u32(7).text("B").u8(1).u64(50).u8(1).u8(9).u8(0));
    let plans = HousePlans::Transfer {
        date: 7,
        to: "B".into(),
        price: 50,
        is_accepted: true,
        offered: Some((9, 0)),
        refusal: None,
    };
    assert_eq!(offered, HouseState::Rented(tenancy(None), plans));
}

#[test]
fn a_state_that_does_not_exist_is_an_error() {
    let package = Output::default().u8(0xC7).u16(1).u32(3).u8(1).u8(5).done();
    assert!(read(&mut Reader::default(), &package).is_err());
}

#[test]
fn what_was_asked_for_has_an_answer() {
    let bid = news(Output::default().u8(0xC3).u32(3).u8(1).u8(0).u8(1));
    assert_eq!(bid, HouseNews::Done(HouseOutcome { house: 3, action: 1, refusal: 0, is_outbid: true }));
    let refused = news(Output::default().u8(0xC3).u32(3).u8(1).u8(17));
    assert_eq!(refused, HouseNews::Done(HouseOutcome { house: 3, action: 1, refusal: 17, is_outbid: false }));
}

#[test]
fn the_account_has_limits() {
    let package = Output::default().u8(0xC6).u32(0).bytes(&[1, 2, 0, 3, 5, 1]).u8(1).u32(8).u16(2).u32(9).u32(10);
    let limits = HouseLimits { debt_until: 0, has: [1, 2, 0], most: [3, 5, 1], own: vec![8], auctioned: vec![9, 10] };
    assert_eq!(news(package), HouseNews::Limits(limits));
}
