// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::Position;

use super::*;
use crate::message::{Openness, Outfit, PreyRenewal, StoreLink, StoreTarget, TeamGoal, TeamStatus, TeamTerms};
use crate::{SLICES, VESSELS};

fn shown(target: StoreTarget) -> Order {
    Order::Store(StoreRequest::Show(StoreLink { target, sorting: 1, from: 3 }))
}

fn bought(with_tokens: bool, answer: StoreAnswer) -> Order {
    Order::Store(StoreRequest::Buy { offer: 9, with_tokens, answer })
}

#[test]
fn each_order_has_its_code() {
    let steps: Vec<u8> = Way::ALL.into_iter().flat_map(|way| Order::Step(way).write()).collect();
    assert_eq!(steps, [0x65, 0x66, 0x67, 0x68, 0x6A, 0x6B, 0x6C, 0x6D]);
    assert_eq!(Order::Path(Way::ALL.to_vec()).write(), [0x64, 8, 3, 1, 7, 5, 2, 8, 6, 4]);
    assert_eq!(Order::Path(vec![Way::East; 500]).write().len(), 2 + MOST_STEPS);
    let others = [
        Order::StopWalking,
        Order::Turn(Direction::West),
        Order::AskChannels,
        Order::AskBlessings,
        Order::Leave,
        Order::Stop,
        Order::ComeBack,
    ];
    assert_eq!(others.map(|order| order.write()), [[0x69], [0x72], [0x97], [0xCF], [0x14], [0xBE], [0x0F]]);
}

#[test]
fn a_thing_is_told_by_where_it_is() {
    let tile = Spot::Tile { at: Position { x: 0x0102, y: 0x0304, z: 7 }, index: 2 };
    let coin = Target { spot: tile, id: 0x0BD7 };
    let worn = Target { spot: Spot::Worn(3), id: 0x0B26 };
    let inside = Target { spot: Spot::Inside { container: 2, slot: 5 }, id: 9 };
    for (order, message) in [
        (Order::TurnWhenBlocked(true), &[0x2E, 0, 1][..]),
        (Order::ShowTitle(9), &[0x81, 14, 9]),
        (Order::Look(coin), &[0x8C, 2, 1, 4, 3, 7, 0xD7, 0x0B, 2][..]),
        (Order::Use { what: worn, window: 1 }, &[0x82, 0xFF, 0xFF, 3, 0, 0, 0x26, 0x0B, 0, 1]),
        (Order::UseWith(inside, coin), &[0x83, 0xFF, 0xFF, 0x42, 0, 5, 9, 0, 5, 2, 1, 4, 3, 7, 0xD7, 0x0B, 2]),
        (Order::UseOn { what: worn, creature: 8 }, &[0x84, 0xFF, 0xFF, 3, 0, 0, 0x26, 0x0B, 0, 8, 0, 0, 0]),
        (
            Order::Move { what: coin, to: worn.spot, amount: 50 },
            &[0x78, 2, 1, 4, 3, 7, 0xD7, 0x0B, 2, 0xFF, 0xFF, 3, 0, 0, 50, 0],
        ),
        (Order::Rotate(coin), &[0x85, 2, 1, 4, 3, 7, 0xD7, 0x0B, 2]),
        (Order::Pack(coin), &[0x8B, 2, 1, 4, 3, 7, 0xD7, 0x0B, 2]),
    ] {
        assert_eq!(order.write(), message, "{order:?}");
    }
}

#[test]
fn the_hunt_of_a_party_is_told() {
    for (order, message) in [
        (Order::ResetPartyHunt, &[0x2B, 0][..]),
        (Order::PriceByLeader(true), &[0x2B, 1, 1]),
        (Order::TellPrices(vec![(9, 300)]), &[0x2B, 2, 1, 0, 9, 0, 0x2C, 1, 0, 0, 0, 0, 0, 0]),
    ] {
        assert_eq!(order.write(), message, "{order:?}");
    }
    assert_eq!(Order::TellPrices(vec![(9, 300); 9000]).write().len(), 4 + MOST_PRICES * 10);
}

#[test]
fn a_container_is_told_by_its_window() {
    for (order, message) in [
        (Order::CloseContainer(3), &[0x87, 3][..]),
        (Order::OpenParent(3), &[0x88, 3]),
        (Order::TurnPage { window: 1, first: 0x0114, filter: 2 }, &[0xCC, 1, 0x14, 1, 2]),
        (Order::Sort { window: 1, by: 7, containers_first: true, nested: false }, &[0x75, 1, 0, 7, 1, 0]),
        (Order::Distribute { window: 1, nested: true }, &[0x75, 1, 1, 1]),
    ] {
        assert_eq!(order.write(), message, "{order:?}");
    }
}

#[test]
fn loot_is_told_by_what_is_done_with_it() {
    let corpse = Target { spot: Spot::Tile { at: Position { x: 0x0102, y: 0x0304, z: 7 }, index: 2 }, id: 9 };
    let bag = Target { spot: Spot::Worn(3), id: 5 };
    let (loot, obtain) = (LootSide::Loot, LootSide::Obtain);
    for (order, message) in [
        (Order::Loot { what: corpse, with_others: false }, &[0x8F, 0, 2, 1, 4, 3, 7, 9, 0, 2][..]),
        (Order::Loot { what: corpse, with_others: true }, &[0x8F, 1, 2, 1, 4, 3, 7, 9, 0, 2]),
        (Order::LootNearby, &[0x8F, 2]),
        (Order::CollectReward(corpse), &[0xFF, 2, 1, 4, 3, 7, 9, 0, 2]),
        (
            Order::KeepLootIn { kind: 30, side: loot, container: Some(bag) },
            &[0x90, 0, 30, 0xFF, 0xFF, 3, 0, 0, 5, 0, 0],
        ),
        (
            Order::KeepLootIn { kind: 30, side: obtain, container: Some(bag) },
            &[0x90, 4, 30, 0xFF, 0xFF, 3, 0, 0, 5, 0, 0],
        ),
        (Order::KeepLootIn { kind: 30, side: loot, container: None }, &[0x90, 1, 30]),
        (Order::KeepLootIn { kind: 30, side: obtain, container: None }, &[0x90, 5, 30]),
        (Order::OpenLootPlace { kind: 2, side: loot }, &[0x90, 2, 2]),
        (Order::OpenLootPlace { kind: 2, side: obtain }, &[0x90, 6, 2]),
        (Order::KeepLootInMain(true), &[0x90, 3, 1]),
        (Order::LootList { accepts: true, things: vec![3031, 5] }, &[0x91, 1, 2, 0, 0xD7, 0x0B, 5, 0]),
    ] {
        assert_eq!(order.write(), message, "{order:?}");
    }
    let long = Order::LootList { accepts: false, things: vec![1; 5000] };
    assert_eq!(long.write().len(), 4 + 2 * MOST_IN_LOOT_LIST);
}

#[test]
fn a_fight_is_told_by_the_number_of_the_creature() {
    let inside = Target { spot: Spot::Inside { container: 2, slot: 5 }, id: 9 };
    for (order, message) in [
        (Order::Attack { creature: 0x0102, count: 3 }, &[0xA1, 2, 1, 0, 0, 3, 0, 0, 0][..]),
        (Order::Follow { creature: 0, count: 4 }, &[0xA2, 0, 0, 0, 0, 4, 0, 0, 0]),
        (Order::LookAt(9), &[0x8D, 9, 0, 0, 0]),
        (Order::Greet(9), &[0xEE, 9, 0, 0, 0]),
        (Order::SayToNpcs("hi".into()), &[0x96, 12, 2, 0, b'h', b'i', 0]),
        (Order::LeaveNpcs, &[0x9E]),
        (Order::LookInShop(0x0102, 5), &[0x79, 2, 1, 5]),
        (
            Order::Buy { ware: (0x0102, 0), amount: 300, ignores_capacity: true, in_bags: false },
            &[0x7A, 2, 1, 0, 44, 1, 1, 0],
        ),
        (Order::Sell { ware: (0x0102, 5), amount: 1, keeps_worn: true }, &[0x7B, 2, 1, 5, 1, 0, 1]),
        (Order::CloseShop, &[0x7C]),
        (
            Order::OfferTrade { what: Target { spot: Spot::Worn(3), id: 0x0B26 }, to: 8 },
            &[0x7D, 0xFF, 0xFF, 3, 0, 0, 0x26, 0x0B, 0, 8, 0, 0, 0],
        ),
        (Order::LookInTrade { is_theirs: true, place: 4 }, &[0x7E, 1, 4]),
        (Order::AcceptTrade, &[0x7F]),
        (Order::RejectTrade, &[0x80]),
        (Order::Stow { what: inside, how: Stow::Amount(9) }, &[0x28, 0, 0xFF, 0xFF, 0x42, 0, 5, 9, 0, 5, 9]),
        (Order::Stow { what: inside, how: Stow::Contents }, &[0x28, 1, 0xFF, 0xFF, 0x42, 0, 5, 9, 0, 5]),
        (Order::Stow { what: inside, how: Stow::Alike }, &[0x28, 2, 0xFF, 0xFF, 0x42, 0, 5, 9, 0, 5]),
        (Order::TakeFromStash { id: 0x0102, amount: 70_000 }, &[0x28, 3, 2, 1, 0x70, 0x11, 1, 0]),
        (Order::OpenSearch, &[0x92]),
        (Order::CloseSearch, &[0x93]),
        (Order::Search { id: 9, tier: None }, &[0x94, 9, 0]),
        (Order::Search { id: 9, tier: Some(2) }, &[0x94, 9, 0, 2]),
        (Order::LeaveMarket, &[0xF4]),
        (Order::WritePaper { number: 7, text: "a\nb".into() }, &[0x89, 7, 0, 0, 0, 3, 0, b'a', b'\n', b'b']),
        (Order::WriteNames { kind: 1, number: 7, text: "A".into() }, &[0x8A, 1, 7, 0, 0, 0, 1, 0, b'A']),
        (Order::AskGuildMessage, &[0x9B]),
        (Order::WriteGuildMessage("A".into()), &[0x9C, 1, 0, b'A']),
        (Order::KnowsExtras, b"\x32\0\x07\0Kinetix"),
        (
            Order::AskGuild(GuildRequest::new("a").number(7_u32).flag(true).text("\\\n\r\t")),
            b"\x32\xE9\x0C\0a\t7\t1\t\\\\\\n\\t",
        ),
        (Order::AskQuests, &[0xF0]),
        (Order::Beasts(BeastRequest::Open), &[0xE1]),
        (Order::Beasts(BeastRequest::Class("A".into())), &[0xE2, 0, 1, 0, b'A']),
        (Order::Beasts(BeastRequest::Races(vec![21, 258])), &[0xE2, 1, 2, 0, 21, 0, 2, 1]),
        (Order::Beasts(BeastRequest::Show(21)), &[0xE3, 21, 0]),
        (Order::Beasts(BeastRequest::Follow { race: 21, on: true }), &[0x2A, 21, 0, 1]),
        (Order::Beasts(BeastRequest::ImproveCharm(7)), &[0xE4, 0, 7]),
        (Order::Beasts(BeastRequest::AssignCharm { charm: 7, race: 21 }), &[0xE4, 1, 7, 21, 0]),
        (Order::Beasts(BeastRequest::RemoveCharm(7)), &[0xE4, 2, 7]),
        (Order::Beasts(BeastRequest::ResetCharms), &[0xE4, 3]),
        (Order::Beasts(BeastRequest::OpenBosses), &[0xAE]),
        (Order::Beasts(BeastRequest::OpenBossPlaces), &[0xAF]),
        (Order::Beasts(BeastRequest::ChooseBoss { place: 2, race: 258 }), &[0xB0, 2, 2, 1, 0, 0]),
        (Order::Beasts(BeastRequest::FightBoss { question: 9, level: 258 }), &[0xC2, 9, 0, 0, 0, 0, 2, 1]),
        (Order::Beasts(BeastRequest::LeaveBoss(9)), &[0xC2, 9, 0, 0, 0, 1]),
        (Order::Beasts(BeastRequest::ChooseDifficulty { question: 9, level: 3 }), &[0xC2, 9, 0, 0, 0, 2, 3, 0]),
        (Order::LookCloser(258), &[0xCD, 3, 2, 1, 1]),
        (Order::LookCloserAt(Spot::Worn(6)), &[0xCD, 0, 0xFF, 0xFF, 6, 0, 0]),
        (Order::LookCloserInShop(258, 5), &[0xCD, 1, 2, 1, 5]),
        (Order::LookCloserInTrade { is_theirs: true, place: 3 }, &[0xCD, 2, 1, 3]),
        (Order::Profile { player: 0, page: ProfilePage::General }, &[0xE5, 0, 0, 0, 0, 1]),
        (Order::Profile { player: 9, page: ProfilePage::Kills(2) }, &[0xE5, 9, 0, 0, 0, 4, 20, 0, 2, 0]),
        (Order::Inspect(InspectRequest::Ask(9)), &[0xCE, 2, 9, 0, 0, 0]),
        (Order::Inspect(InspectRequest::AllowAll(false)), &[0xCE, 7]),
        (Order::AskMissions(258), &[0xF1, 2, 1]),
        (Order::FollowMissions { missions: vec![1058, 3], new: true, lets_go: false }, &[0xD0, 2, 34, 4, 3, 0, 1, 0]),
        (Order::SeeOffers(OfferPage::History, false), &[0xF5, 1]),
        (Order::SeeOffers(OfferPage::Own, false), &[0xF5, 2]),
        (Order::SeeOffers(OfferPage::Of { id: 9, tier: 0 }, false), &[0xF5, 3, 9, 0]),
        (Order::SeeOffers(OfferPage::Of { id: 9, tier: 2 }, true), &[0xF5, 3, 9, 0, 2]),
        (
            Order::MakeOffer { sells: true, id: 9, tier: Some(2), amount: 5, price: 7, is_anonymous: true },
            &[0xF6, 1, 9, 0, 2, 5, 0, 7, 0, 0, 0, 0, 0, 0, 0, 1],
        ),
        (Order::Store(StoreRequest::Open), &[0xFA]),
        (shown(StoreTarget::Home), &[0xFB, 0, 1, 3]),
        (shown(StoreTarget::KnownPage(9)), &[0xFB, 1, 9, 1, 3]),
        (shown(StoreTarget::Page { name: "A".into(), group: "B".into() }), &[0xFB, 2, 1, 0, b'A', 1, 0, b'B', 1, 3]),
        (shown(StoreTarget::KnownOffer(8)), &[0xFB, 3, 8, 1, 3]),
        (shown(StoreTarget::Offer(9)), &[0xFB, 4, 9, 0, 0, 0, 1, 3]),
        (shown(StoreTarget::Search("A".into())), &[0xFB, 5, 1, 0, b'A', 1, 3]),
        (bought(true, StoreAnswer::None), &[0xFC, 9, 0, 0, 0, 1, 0]),
        (bought(false, StoreAnswer::Name("A".into())), &[0xFC, 9, 0, 0, 0, 0, 1, 1, 0, b'A']),
        (
            bought(false, StoreAnswer::Hireling { name: "A".into(), is_male: false }),
            &[0xFC, 9, 0, 0, 0, 0, 3, 1, 0, b'A', 2],
        ),
        (bought(false, StoreAnswer::Character("A".into())), &[0xFC, 9, 0, 0, 0, 0, 4, 1, 0, b'A']),
        (Order::Store(StoreRequest::Describe(9)), &[0xE8, 9, 0, 0, 0]),
        (Order::Store(StoreRequest::OpenHistory(20)), &[0xFD, 20]),
        (Order::Store(StoreRequest::TurnHistory { page: 2, lines: 20 }), &[0xFE, 2, 0, 0, 0, 20]),
        (Order::Store(StoreRequest::Examine(7)), &[0xC9, 7, 0, 0, 0]),
        (Order::Store(StoreRequest::GiveCoins { to: "A".into(), coins: 25 }), &[0xEF, 1, 0, b'A', 25, 0, 0, 0]),
        (
            Order::Store(StoreRequest::NameHireling { name: "A".into(), offer: 9, hireling: 1 }),
            &[0xEC, 1, 0, b'A', 9, 0, 0, 0, 1, 0, 0, 0],
        ),
        (Order::CancelOffer(OfferId { time: 9, number: 3 }), &[0xF7, 9, 0, 0, 0, 3, 0]),
        (Order::AcceptOffer(OfferId { time: 9, number: 3 }, 4), &[0xF8, 9, 0, 0, 0, 3, 0, 4, 0]),
        (Order::OpenFound { in_inbox: true, place: 3 }, &[0x95, 0xFF, 0xFF, 0x21, 0, 3]),
        (Order::TakeFound { id: 9, tier: None, in_inbox: false }, &[0x29, 9, 0, 1]),
        (Order::TakeFound { id: 9, tier: Some(0), in_inbox: true }, &[0x29, 9, 0, 0, 0]),
        (
            Order::Look(Target { spot: Spot::Found { in_inbox: false, place: 4 }, id: 9 }),
            &[0x8C, 0xFF, 0xFF, 0x20, 0, 4, 9, 0, 4],
        ),
        (Order::Tactics(Tactics { chases: true, is_secure: false, pvp: 2 }), &[0xA0, 1, 0, 2]),
    ] {
        assert_eq!(order.write(), message, "{order:?}");
    }
}

#[test]
fn a_party_is_asked_for_by_the_number_of_the_player() {
    for (order, message) in [
        (Order::InviteToParty(0x0102), &[0xA3, 2, 1, 0, 0][..]),
        (Order::JoinParty(9), &[0xA4, 9, 0, 0, 0]),
        (Order::RevokeInvitation(9), &[0xA5, 9, 0, 0, 0]),
        (Order::PassLeadership(9), &[0xA6, 9, 0, 0, 0]),
        (Order::LeaveParty, &[0xA7]),
        (Order::ShareExperience(true), &[0xA8, 1]),
        (Order::JoinFight(9), &[0x8E, 9, 0, 0, 0]),
    ] {
        assert_eq!(order.write(), message, "{order:?}");
    }
}

#[test]
fn a_spell_says_where_it_goes() {
    let at = Position { x: 0x0102, y: 0x0304, z: 7 };
    for (aim, end) in [
        (Aim::Ahead, &[0][..]),
        (Aim::Chosen(at), &[1, 2, 1, 4, 3, 7]),
        (Aim::Pointed(at), &[2, 2, 1, 4, 3, 7]),
        (Aim::Target, &[3]),
        (Aim::Own, &[4]),
    ] {
        let message = [&[0x96, 1, 2, 0, b'e', b'x'][..], end].concat();
        assert_eq!(Order::Cast { words: "ex".into(), aim }.write(), message);
    }
}

#[test]
fn what_is_said_goes_with_who_hears_it() {
    let text = || "é".to_owned();
    for (order, message) in [
        (Order::Say(Voice::Yell, text()), &[0x96, 3, 1, 0, 0xE9, 0][..]),
        (Order::SayTo { name: "Bo".into(), text: text() }, &[0x96, 5, 2, 0, b'B', b'o', 1, 0, 0xE9, 0]),
        (Order::SayIn { channel: 3, text: text() }, &[0x96, 7, 3, 0, 1, 0, 0xE9, 0]),
        (Order::OpenChannel(0x0102), &[0x98, 2, 1]),
        (Order::Equip { id: 5, tier: None }, &[0x77, 5, 0]),
        (Order::Equip { id: 5, tier: Some(3) }, &[0x77, 5, 0, 3]),
        (Order::CloseChannel(7), &[0x99, 7, 0]),
        (Order::OpenPrivate("Bo".into()), &[0x9A, 2, 0, b'B', b'o']),
    ] {
        assert_eq!(order.write(), message, "{order:?}");
    }
}

#[test]
fn what_somebody_wears_is_written_for_each_one() {
    let outfit = Outfit {
        look: 128,
        colors: [1, 2, 3, 4],
        addons: 3,
        mount: 258,
        mount_colors: [5, 6, 7, 8],
        ..Outfit::default()
    };
    let at = Position { x: 258, y: 3, z: 7 };
    let podium = Target { spot: Spot::Tile { at, index: 1 }, id: 5 };
    let orders: [(WardrobeRequest, &[u8]); 8] = [
        (WardrobeRequest::Open, &[0xD2, 0]),
        (WardrobeRequest::Try(258), &[0xD2, 1, 2, 1]),
        (
            WardrobeRequest::Wear { outfit, rides: true, familiar: 9, any_mount: false },
            &[0xD3, 0, 128, 0, 1, 2, 3, 4, 3, 2, 1, 5, 6, 7, 8, 1, 9, 0, 0],
        ),
        (WardrobeRequest::DressHireling { outfit, creature: 9 }, &[0xD3, 1, 128, 0, 1, 2, 3, 4, 3, 9, 0, 0, 0]),
        (
            WardrobeRequest::Show { outfit, at, id: 5, stack: 1, direction: Direction::West, shows_podium: true },
            &[0xD3, 2, 128, 0, 1, 2, 3, 4, 3, 2, 1, 3, 0, 7, 5, 0, 1, 2, 1, 5, 6, 7, 8, 3, 1],
        ),
        (WardrobeRequest::Ride(true), &[0xD4, 1]),
        (WardrobeRequest::OpenPodium(podium), &[0x86, 2, 1, 3, 0, 7, 5, 0, 1]),
        (
            WardrobeRequest::ShowCreature {
                race: 258,
                at,
                id: 5,
                stack: 1,
                direction: Direction::East,
                shows_podium: true,
                shows_creature: false,
            },
            &[0x9F, 2, 1, 0, 0, 2, 1, 3, 0, 7, 5, 0, 1, 1, 1, 0],
        ),
    ];
    for (request, message) in orders {
        assert_eq!(Order::Wardrobe(request.clone()).write(), message, "{request:?}");
    }
}

#[test]
fn the_map_of_the_cyclopedia_is_asked_for_points_and_given_gold() {
    let orders: [(AtlasRequest, &[u8]); 3] = [
        (AtlasRequest::ResetPoints(28), &[0xDB, 0, 28, 0]),
        (AtlasRequest::Donate { area: 24, gold: 258 }, &[0xDB, 1, 24, 0, 2, 1, 0, 0]),
        (AtlasRequest::ShowPoints(28), &[0xDB, 2, 28, 0]),
    ];
    for (request, message) in orders {
        assert_eq!(Order::Atlas(request).write(), message, "{request:?}");
    }
}

#[test]
fn what_is_done_with_a_house_says_which_one() {
    let bytes = |request: HouseRequest| Order::Houses(request).write();
    assert_eq!(bytes(HouseRequest::Show("Ab".into())), [0xAD, 0, 2, 0, b'A', b'b']);
    assert_eq!(bytes(HouseRequest::Bid { house: 7, limit: 300 }), [0xAD, 1, 7, 0, 0, 0, 44, 1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(bytes(HouseRequest::MoveOut { house: 7, date: 2 }), [0xAD, 2, 7, 0, 0, 0, 2, 0, 0, 0]);
    let given = HouseRequest::Transfer { house: 7, date: 2, to: "B".into(), price: 5 };
    assert_eq!(bytes(given), [0xAD, 3, 7, 0, 0, 0, 2, 0, 0, 0, 1, 0, b'B', 5, 0, 0, 0, 0, 0, 0, 0]);
    let others = [HouseRequest::Keep(7), HouseRequest::CancelTransfer(7), HouseRequest::Accept(7)];
    for (request, kind) in others.into_iter().chain([HouseRequest::Reject(7)]).zip(4..) {
        assert_eq!(bytes(request), [0xAD, kind, 7, 0, 0, 0]);
    }
}

#[test]
fn what_is_done_with_a_prey_says_which_one() {
    let bytes = |request| Order::Prey { slot: 2, request }.write();
    assert_eq!(bytes(PreyRequest::List), [0xEB, 2, 0]);
    assert_eq!(bytes(PreyRequest::Bonus), [0xEB, 2, 1]);
    assert_eq!(bytes(PreyRequest::Choose(8)), [0xEB, 2, 2, 8]);
    assert_eq!(bytes(PreyRequest::Any), [0xEB, 2, 3]);
    assert_eq!(bytes(PreyRequest::ChooseAny(300)), [0xEB, 2, 4, 44, 1]);
    assert_eq!(bytes(PreyRequest::Renew(PreyRenewal::Lock)), [0xEB, 2, 5, 2]);
}

#[test]
fn what_is_done_in_the_task_board_is_written() {
    let bytes = |request| Order::Tasks(request).write();
    assert_eq!(Order::FightInSoulpit(258).write(), [0xBA, 2, 1]);
    let plain = [
        (TaskRequest::ShowBounties, 0),
        (TaskRequest::ShowWeek, 1),
        (TaskRequest::Reroll, 3),
        (TaskRequest::ClaimReroll, 4),
        (TaskRequest::ClaimReward, 6),
        (TaskRequest::ShowShop, 10),
        (TaskRequest::OpenPlace, 12),
    ];
    for (request, action) in plain {
        assert_eq!(bytes(request), [0x5F, action]);
    }
    assert_eq!(bytes(TaskRequest::ChooseBounties { difficulty: 2, is_elite: true }), [0x5F, 2, 2, 1]);
    assert_eq!(bytes(TaskRequest::Select(2)), [0x5F, 5, 2]);
    assert_eq!(bytes(TaskRequest::Upgrade(3)), [0x5F, 7, 3]);
    assert_eq!(bytes(TaskRequest::Deliver(4)), [0x5F, 8, 4]);
    assert_eq!(bytes(TaskRequest::ChooseWeek(1)), [0x5F, 9, 1]);
    assert_eq!(bytes(TaskRequest::Buy(300)), [0x5F, 11, 44, 1]);
    let place = |race, is_wanted| bytes(TaskRequest::SetPlace { place: 1, race, is_wanted });
    assert_eq!((place(None, true), place(None, false)), (vec![0x5F, 13, 1, 0], vec![0x5F, 14, 1, 0]));
    assert_eq!(
        (place(Some(21), true), place(Some(21), false)),
        (vec![0x5F, 15, 1, 0, 21, 0], vec![0x5F, 16, 1, 0, 21, 0])
    );
}

#[test]
fn what_is_done_at_the_shrine_is_written() {
    let bytes = |request| Order::Imbuing(request).write();
    let target = Target { spot: Spot::Inside { container: 2, slot: 5 }, id: 300 };
    assert_eq!(bytes(ImbuingRequest::Choose(target)), [0xB2, 1, 0xFF, 0xFF, 0x42, 0, 5, 44, 1, 5]);
    assert_eq!(bytes(ImbuingRequest::Scrolls), [0xB2, 2]);
    assert_eq!(bytes(ImbuingRequest::Imbue { place: 1, number: 300 }), [0xD5, 1, 44, 1, 0, 0]);
    assert_eq!(bytes(ImbuingRequest::Clear(2)), [0xD6, 2]);
    assert_eq!(bytes(ImbuingRequest::Close), [0xD7]);
    assert_eq!(bytes(ImbuingRequest::Follow(true)), [0x60, 1]);
}

#[test]
fn what_is_asked_about_the_daily_rewards_is_written() {
    let bytes = |request| Order::Reward(request).write();
    assert_eq!(bytes(RewardRequest::Open), [0xD8]);
    assert_eq!(bytes(RewardRequest::Past), [0xD9]);
    assert_eq!(bytes(RewardRequest::Take { at_shrine: true }), [0xDA, 1, 0]);
    assert_eq!(bytes(RewardRequest::TakeOfCalendar(4)), [0x5E, 4]);
}

#[test]
fn what_is_done_at_the_forge_is_written() {
    let bytes = |request| Order::Forge(request).write();
    let fusion = ForgeRequest::Fuse { first: 300, tier: 1, second: 300, for_luck: true, for_safety: false };
    assert_eq!(bytes(fusion), [0xBF, 0, 0, 44, 1, 1, 44, 1, 1, 0]);
    let converged = ForgeRequest::FuseByConvergence { first: 300, tier: 1, second: 301 };
    assert_eq!(bytes(converged), [0xBF, 0, 1, 44, 1, 1, 45, 1]);
    let transfer = ForgeRequest::Transfer { converges: true, from: 300, tier: 2, to: 301 };
    assert_eq!(bytes(transfer), [0xBF, 1, 1, 44, 1, 2, 45, 1]);
    assert_eq!(bytes(ForgeRequest::MakeSlivers), [0xBF, 2]);
    assert_eq!(bytes(ForgeRequest::MakeCore), [0xBF, 3]);
    assert_eq!(bytes(ForgeRequest::RaiseLimit), [0xBF, 4]);
    assert_eq!(bytes(ForgeRequest::Past(2)), [0xC0, 2, 0, 9]);
}

#[test]
fn what_is_asked_of_the_wheel_is_written() {
    let bytes = |request| Order::Wheel(Box::new(request)).write();
    assert_eq!(bytes(WheelRequest::Ask(0x0102_0304)), [0x61, 4, 3, 2, 1]);
    let (mut slices, mut vessels) = ([0; SLICES], [None; VESSELS]);
    (slices[0], slices[35], vessels[0], vessels[7]) = (200, 300, Some(9), Some(10));
    let written = bytes(WheelRequest::Apply { slices, vessels });
    assert_eq!((written[..3].to_vec(), written[71..].to_vec()), (vec![0x62, 200, 0], vec![44, 1, 0x81, 9, 0, 10, 0]));
    let gem = |request| bytes(WheelRequest::Gem(request));
    assert_eq!(gem(GemRequest::Dismantle(300)), [0xE7, 0, 44, 1]);
    assert_eq!(gem(GemRequest::Reveal(2)), [0xE7, 1, 2]);
    assert_eq!(gem(GemRequest::Accept { gem: 300, place: 1 }), [0xE7, 2, 44, 1, 1]);
    assert_eq!(gem(GemRequest::Lock(300)), [0xE7, 3, 44, 1]);
    assert_eq!(gem(GemRequest::Improve { is_supreme: true, number: 9 }), [0xE7, 4, 0, 9]);
    assert_eq!(gem(GemRequest::Improve { is_supreme: false, number: 9 }), [0xE7, 4, 1, 9]);
    assert_eq!(gem(GemRequest::Reshape { gem: 300, place: 2 }), [0xE7, 5, 44, 1, 2]);
}

#[test]
fn perks_are_picked_and_shaped() {
    let bytes = |request| Order::Proficiency(request).write();
    assert_eq!(bytes(ProficiencyRequest::Show(300)), [0xB3, 0, 0x2C, 1]);
    assert_eq!(bytes(ProficiencyRequest::ShowAll), [0xB3, 1]);
    let pick = |perks| ProficiencyRequest::Pick { weapon: 300, perks };
    assert_eq!(bytes(pick(Vec::new())), [0xB3, 2, 0x2C, 1]);
    assert_eq!(bytes(pick(vec![(0, 1), (1, 0)])), [0xB3, 3, 0x2C, 1, 2, 0, 1, 1, 0]);
    let work = |work| ProficiencyRequest::Work { weapon: 300, perk: (2, 1), work };
    assert_eq!(bytes(work(PerkWork::Shape)), [0xB3, 4, 0x2C, 1, 2, 1]);
    assert_eq!(bytes(work(PerkWork::Take(2))), [0xB3, 8, 0x2C, 1, 2, 1, 2]);
    assert_eq!(bytes(work(PerkWork::Clear)), [0xB3, 9, 0x2C, 1, 2, 1]);
    assert_eq!(Order::LookCloserAtWeapon(300).write(), [0xCD, 4, 0x2C, 1, 1]);
}

#[test]
fn what_is_asked_about_the_vips_is_written() {
    let bytes = |request| Order::Vip(request).write();
    assert_eq!(bytes(VipRequest::Add("Bo".into())), [0xDC, 2, 0, b'B', b'o']);
    assert_eq!(bytes(VipRequest::Remove(7)), [0xDD, 7, 0, 0, 0]);
    let change = VipRequest::Change { number: 7, about: "x".into(), icon: 3, tells: true, groups: vec![1, 4] };
    assert_eq!(bytes(change), [0xDE, 7, 0, 0, 0, 1, 0, b'x', 3, 0, 0, 0, 1, 2, 1, 4]);
    assert_eq!(bytes(VipRequest::AddGroup("x".into())), [0xDF, 1, 1, 0, b'x']);
    assert_eq!(bytes(VipRequest::NameGroup(4, "x".into())), [0xDF, 2, 4, 1, 0, b'x']);
    assert_eq!(bytes(VipRequest::RemoveGroup(4)), [0xDF, 3, 4]);
}

#[test]
fn what_is_asked_about_the_friends_is_written() {
    let bytes = |request| Order::Friends(request).write();
    let alone = [
        (FriendRequest::Friends, 0),
        (FriendRequest::Invitations, 1),
        (FriendRequest::Blocked, 2),
        (FriendRequest::Badges, 12),
        (FriendRequest::Rules, 15),
    ];
    for (request, kind) in alone {
        assert_eq!(bytes(request), [0x81, kind]);
    }
    let of_account = [
        (FriendRequest::Invite(7), 3),
        (FriendRequest::Decline(7), 5),
        (FriendRequest::Cancel(7), 6),
        (FriendRequest::Block(7), 7),
        (FriendRequest::Unblock(7), 8),
        (FriendRequest::Unfriend(7), 9),
    ];
    for (request, kind) in of_account {
        assert_eq!(bytes(request), [0x81, kind, 7, 0, 0, 0]);
    }
    assert_eq!(bytes(FriendRequest::Accept { account: 7, group: 3 }), [0x81, 4, 7, 0, 0, 0, 3]);
    assert_eq!(bytes(FriendRequest::Regroup { account: 7, group: 1 }), [0x81, 10, 7, 0, 0, 0, 1]);
    assert_eq!(bytes(FriendRequest::Search("Bo".into())), [0x81, 11, 2, 0, b'B', b'o']);
    assert_eq!(bytes(FriendRequest::ShowBadge { number: 5, is_shown: true }), [0x81, 13, 5, 0, 0, 0, 1]);
    let rule = Openness { group: 2, characters: true, account: false, inspection: true };
    assert_eq!(bytes(FriendRequest::SetRule(rule)), [0x81, 16, 2, 1, 0, 1]);
}

#[test]
fn what_is_asked_about_the_highscores_is_written() {
    let all = HighscoreRequest {
        page: Some(2),
        category: 8,
        vocation: -1,
        world: "A".into(),
        kinds: vec![0, 4],
        protection: -1,
        rows: 20,
    };
    let of_all = [0xB1, 0, 8, 255, 255, 255, 255, 1, 0, b'A', 2, 0, 4, 255, 2, 0, 20];
    assert_eq!(Order::Highscores(all.clone()).write(), of_all);
    let own = HighscoreRequest { page: None, kinds: vec![], ..all };
    assert_eq!(Order::Highscores(own).write(), [0xB1, 1, 8, 255, 255, 255, 255, 1, 0, b'A', 0, 255, 20]);
}

#[test]
fn what_is_asked_about_the_teams_is_written() {
    let bytes = |request| Order::Teams(request).write();
    assert_eq!((bytes(TeamRequest::Own), bytes(TeamRequest::Unlist)), (vec![0x2C, 0], vec![0x2C, 1]));
    let judge = TeamRequest::Judge { character: 7, status: TeamStatus::Rejected };
    assert_eq!(bytes(judge), [0x2C, 2, 7, 0, 0, 0, 4]);
    assert_eq!(bytes(TeamRequest::All), [0x2D, 0]);
    assert_eq!(bytes(TeamRequest::Join(7)), [0x2D, 1, 7, 0, 0, 0]);
    assert_eq!(bytes(TeamRequest::Leave(7)), [0x2D, 2, 7, 0, 0, 0]);
    let terms = TeamTerms { levels: (8, 100), vocations: 18, goal: TeamGoal::Hunt(7, 9), ..TeamTerms::default() };
    let begun = [0x2C, 3, 8, 0, 100, 0, 18];
    let open = [255, 255, 255, 255, 1, 1, 0, 0, 0, 2, 7, 0, 9, 0];
    assert_eq!(bytes(TeamRequest::List { terms, brings_party: true }), [&begun[..], &open].concat());
    let terms = TeamTerms { size: Some(5), places: Some(3), starts: Some(1000), goal: TeamGoal::Quest(4), ..terms };
    let told = [5, 0, 3, 0, 0, 0xE8, 3, 0, 0, 3, 4, 0];
    assert_eq!(bytes(TeamRequest::List { terms, brings_party: false }), [&begun[..], &told].concat());
}
