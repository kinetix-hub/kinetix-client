// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn page(kind: u8) -> Output {
    Output::default().u8(0x5B).u8(kind)
}

fn news(package: Output) -> TaskNews {
    let Message::Tasks(news) = one(package) else { panic!("not about tasks") };
    *news
}

fn bounty(stage: u8) -> Output {
    let begun = page(0).u8(1).u8(2).u16(21).u16(300).u32(5_000).u32(10_000).u16(27).u16(12);
    begun.u8(stage).u8(3).u8(1).u16(40).u8(1).u8(0).u16(60)
}

fn rest(output: Output, claim: u8) -> Output {
    let chosen = output.u8(4).u8(claim).u8(3).u8(1);
    let gifts = (1..=4).fold(chosen, |output, gift| output.u16(gift).u8((gift % 2) as u8).u16(gift * 12));
    gifts.u8(2).u8(1).u16(21).u16(22).u8(0).u16(0).u16(0).u8(10)
}

#[test]
fn the_bounties_come_with_the_talisman_and_the_places() {
    let TaskNews::Bounties(bounties) = news(rest(bounty(1), 2)) else { panic!("another page") };
    let task = Bounty {
        index: 2,
        race: 21,
        required: 300,
        current: 12,
        experience: 5_000,
        elite_experience: 10_000,
        points: 27,
        elite_points: 60,
        dust: 40,
        stage: BountyStage::Hunted,
        tier: 3,
        is_elite: true,
        is_escalated: true,
        is_beast_complete: false,
    };
    assert_eq!(bounties.tasks, [task]);
    assert_eq!((bounties.rerolls, bounties.claim, bounties.most_rerolls), (4, RerollClaim::Full, 10));
    assert_eq!((bounties.difficulty, bounties.is_elite), (3, true));
    assert_eq!(bounties.talisman[2], TalismanGift { level: 3, may_rise: true, price: 36 });
    assert_eq!(bounties.places[0], BountyPlace { is_open: true, wanted: 21, unwanted: 22 });
    assert!(!bounties.places[1].is_open);
}

#[test]
fn the_week_has_what_to_hunt_and_what_to_bring() {
    let kills = page(1).u16(4_000).u16(37).u8(1).u16(21).u16(80).u16(80).u8(1);
    let things = kills.u8(1).u8(0).u32(3_031).u32(20).u32(7).u8(0);
    let told = things.u8(3).u32(900).u32(800).u8(1).u8(0).u8(1).u8(2).u32(1_800_000_000).u8(1).u32(110).u32(1);
    let week = WeeklyTasks {
        any: WeeklyKill { required: 4_000, current: 37, ..WeeklyKill::default() },
        kills: vec![WeeklyKill { race: 21, required: 80, current: 80, is_beast_complete: true }],
        deliveries: vec![WeeklyDelivery { index: 0, item: 3_031, required: 20, owned: 7, is_done: false }],
        difficulty: 3,
        hardest: 2,
        is_choosing: true,
        kill_experience: 900,
        delivery_experience: 800,
        kills_done: 1,
        deliveries_done: 0,
        ends_at: 1_800_000_000,
        has_expansion: true,
        points: 110,
        soulseals: 1,
    };
    assert_eq!(news(told), TaskNews::Week(week));
}

#[test]
fn each_thing_of_the_shop_is_told_in_its_own_way() {
    let things = page(2).u8(8).u8(0).text("a").text("b").u32(1).u32(50).u8(0);
    let looks = things.u8(1).text("a").text("").u32(2).u32(50).u8(1).u8(2).text("a").text("").u32(3).u8(1);
    let house = looks.u32(50).u8(3).u8(3).text("a").text("").u32(4).u32(5).u32(50).u8(4);
    let points = house.u8(4).u16(6).u32(50).u8(2).u8(5).u16(7).u32(50).u8(0);
    let TaskNews::Shop(offers) = news(points.u8(6).u32(50).u8(4).u8(7).u32(50).u8(0)) else { panic!("another page") };
    let wares = [
        (TaskWare::Item(1), TaskOfferState::Ready),
        (TaskWare::Mount(2), TaskOfferState::Unavailable),
        (TaskWare::Outfit { look: 3, addons: 1 }, TaskOfferState::NeedsOutfit),
        (TaskWare::Furniture { first: 4, second: 5 }, TaskOfferState::Owned),
        (TaskWare::PromotionPoint { bought: 6 }, TaskOfferState::TooExpensive),
        (TaskWare::ElitePromotionPoint { bought: 7 }, TaskOfferState::Ready),
        (TaskWare::WeeklyTalisman, TaskOfferState::Owned),
        (TaskWare::MoreRerolls, TaskOfferState::Ready),
    ];
    assert!(offers.iter().all(|offer| offer.price == 50));
    assert_eq!(offers.iter().map(|offer| (offer.ware.clone(), offer.state)).collect::<Vec<_>>(), wares);
    assert_eq!((offers[0].name.as_str(), offers[0].words.as_str(), offers[7].name.as_str()), ("a", "b", ""));
}

#[test]
fn a_task_board_that_does_not_exist_is_refused() {
    let wrong =
        [page(3), rest(bounty(3), 0), rest(bounty(0), 3), page(2).u8(1).u8(8), page(2).u8(1).u8(6).u32(1).u8(5)];
    for package in wrong {
        assert!(read(&mut Reader::default(), &package.done()).is_err());
    }
    let whole = rest(bounty(0), 0).done();
    assert!(read(&mut Reader::default(), &whole[..whole.len() - 1]).is_err(), "cut short");
}

#[test]
fn the_soulpit_tells_whose_animus_mastery_there_is() {
    let all = Output::default().u8(0xBA).u16(2).u16(21).u16(258);
    assert_eq!(one(all), Message::Soulseals(vec![21, 258]));
    assert_eq!(one(Output::default().u8(0xBA).u16(0)), Message::Soulseals(Vec::new()));
    let cut = Output::default().u8(0xBA).u16(2).u16(21).done();
    assert!(read(&mut Reader::default(), &cut).is_err());
}
