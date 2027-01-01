// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::{EffectSource, SoundSource};

use super::*;
use crate::bytes::Output;

mod market;
mod paper;

/// 100 is plain, 101 has an amount, 102 has everything else and there is no 200.
fn types(id: u16) -> Option<ItemParts> {
    let all = [ItemParts::CONTAINER, ItemParts::PODIUM, ItemParts::TIER, ItemParts::TIME, ItemParts::PACKED];
    match id {
        100 => Some(ItemParts::default()),
        101 => Some(ItemParts::AMOUNT),
        102 => Some(all.into_iter().fold(ItemParts::default(), ItemParts::with)),
        _ => None,
    }
}

fn read(reader: &mut Reader, package: &[u8]) -> std::result::Result<Vec<Message>, MessageError> {
    reader.read(package, &types).collect()
}

fn one(package: Output) -> Message {
    let mut all = read(&mut Reader::default(), &package.done()).unwrap();
    assert_eq!(all.len(), 1);
    all.remove(0)
}

fn at(x: u16, y: u16, z: u8) -> Position {
    Position { x, y, z }
}

fn position(out: Output, at: Position) -> Output {
    out.u16(at.x).u16(at.y).u8(at.z)
}

/// A whole map with one item where the player is and nothing else.
fn map(center: Position) -> Vec<u8> {
    let out = position(Output::default().u8(0x64), center);
    // The floors above and below the player do not change how far it is in the first one that is sent.
    let floors: usize = if center.z > 7 { 5 } else { 8 };
    let before = 18 * 14 * if center.z > 7 { 2 } else { usize::from(7 - center.z) } + 8 * 14 + 6;
    let total = 18 * 14 * floors;
    // The first tile is missing with those after it, in runs of at most 255.
    let missing = |mut out: Output, mut count: usize| {
        while count > 0 {
            let run = count.min(256);
            out = out.u8((run - 1) as u8).u8(0xFF);
            count -= run;
        }
        out
    };
    let out = missing(out, before).u16(100);
    // What follows the item closes its tile and may bring missing ones.
    let after = total - before - 1;
    let first = after.min(255);
    missing(out.u8(first as u8).u8(0xFF), after - first).done()
}

#[test]
fn a_map_puts_things_in_their_place() {
    for center in [at(100, 200, 7), at(100, 200, 3), at(100, 200, 10)] {
        let all = read(&mut Reader::default(), &map(center)).unwrap();
        let [Message::Map { center: said, tiles }] = &all[..] else { panic!("{all:?}") };
        assert_eq!(*said, center);
        let found: Vec<_> = tiles.iter().filter(|tile| !tile.things.is_empty()).collect();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].at, center);
        // The corner of a floor above is one tile further for each floor.
        assert!(tiles.iter().any(|tile| tile.at == at(center.x - 8 + 1, center.y - 6 + 1, center.z - 1)));
    }
}

#[test]
fn a_step_shows_the_edge_it_uncovered() {
    let mut reader = Reader::default();
    assert_eq!(read(&mut reader, &[0x65, 0, 0xFF]).unwrap_err().problem, MessageProblem::NoMap);
    read(&mut reader, &map(at(100, 200, 7))).unwrap();
    // North and then east, with an item in the first tile of each.
    let edges = [(0x65, 18 * 8, at(100, 199, 7), at(92, 193, 7)), (0x66, 14 * 8, at(101, 199, 7), at(110, 193, 7))];
    for (code, size, center, corner) in edges {
        let message = Output::default().u8(code).u16(100).u8(size - 1).u8(0xFF).done();
        let all = read(&mut reader, &message).unwrap();
        let [Message::Edge { center: said, tiles }] = &all[..] else { panic!("{all:?}") };
        assert_eq!((*said, tiles.len()), (center, usize::from(size)));
        assert_eq!((tiles[0].at, tiles[0].things.len()), (corner, 1));
    }
}

#[test]
fn every_part_of_an_item_is_read() {
    let out = position(Output::default().u8(0x6A), at(1, 2, 7)).u8(1).u16(102);
    // Container with two marks, podium with a creature on a mount, tier, time and what is packed.
    let out = out.u8(1 | 4 | 8).u32(1).u32(2);
    let out = out.u16(30).u32(0).u8(3).u16(40).bytes(&[5, 6, 7, 8]).u8(1).u8(1);
    let Message::Added { thing: Thing::Item(item), index: 1, .. } = one(out.u8(4).u32(60).u8(1).u16(100)) else {
        panic!()
    };
    assert_eq!((item.id, item.tier, item.left, item.packed), (102, 4, Some((60, true)), 100));
    let podium = item.podium.unwrap();
    assert_eq!((podium.outfit.mount, podium.outfit.mount_colors), (40, [5, 6, 7, 8]));
    assert_eq!(podium.direction, Direction::East);
}

fn rat(out: Output) -> Output {
    // New, in place of 3, monster.
    let out = out.u16(0x61).u32(3).u32(9).u8(1).text("Rat").u8(100).u8(2);
    let out = out.u16(21).bytes(&[1, 2, 3, 4]).u8(0).u16(0);
    // Light, speed, one icon, one echo, skull, shield, emblem.
    let out = out.bytes(&[0, 0]).u16(134).u8(1).bytes(&[1, 0, 5, 0, 0]).bytes(&[1, 0]).bytes(&[0, 0, 7]);
    out.bytes(&[1, 0, 0xFF, 0, 1])
}

#[test]
fn creatures_are_read_new_and_known() {
    let place = |out: Output| position(out.u8(0x6A), at(1, 2, 7)).u8(1);
    let Message::Added { thing: Thing::Creature(rat), .. } = one(rat(place(Output::default()))) else { panic!() };
    assert_eq!((rat.id, rat.kind, rat.speed, rat.blocks), (9, Kind::Monster, 134, true));
    assert_eq!(rat.new, Some(("Rat".into(), 7, 3)));
    assert_eq!((&*rat.icons, rat.echo), (&[Icon { picture: 1, group: 0, count: 5 }][..], Some(Echo::Warden)));

    // A player the client knows, who looks like an item.
    let known = place(Output::default()).u16(0x62).u32(8).u8(50).u8(0).u16(0).u16(100).u16(0);
    let known = known.bytes(&[0, 0]).u16(200).bytes(&[0, 0, 0, 0]).bytes(&[0, 4]).bytes(&[0, 0xFF, 0, 0]);
    let Message::Added { thing: Thing::Creature(known), .. } = one(known) else { panic!() };
    assert_eq!((known.new, known.kind, known.outfit.item), (None, Kind::Player(4), 100));
}

#[test]
fn where_the_loot_goes_is_read() {
    let told = Output::default().u8(0xC0).u8(1).u8(2).u8(30).u16(2853).u16(0).u8(1).u16(0).u16(2854);
    let places = vec![LootPlace { kind: 30, loot: 2853, obtain: 0 }, LootPlace { kind: 1, loot: 0, obtain: 2854 }];
    assert_eq!(one(told), Message::LootPlaces(LootPlaces { uses_main: true, places }));
}

#[test]
fn what_the_player_is_under_is_read() {
    let start = |code: u8| Output::default().u8(code);
    let standing = start(0x9F).u8(1).u32(9).u8(3).u8(1).u16(2).u16(5).u16(6).u8(0);
    assert_eq!(one(standing), Message::Standing(Standing { has_premium: true, vocation: 3, has_shield: false }));
    let conditions = start(0xA2).u32(1 << 30).u32(0).u8(4);
    assert_eq!(one(conditions), Message::Conditions { marks: 1 << 30, taint: 4 });
    assert_eq!(one(start(0xA9).u8(1)), Message::Rests(true));
    let tactics = Tactics { chases: true, is_secure: false, pvp: 3 };
    assert_eq!(one(start(0xA7).u8(1).u8(0).u8(3)), Message::Tactics(tactics));
    assert_eq!(one(start(0xA3).u32(0).u32(0)), Message::TargetLost);
    assert_eq!(one(start(0xC1).u8(0).u8(5)), Message::Monk(Monk::Harmony(5)));
    assert_eq!(one(start(0xC1).u8(1).u8(1)), Message::Monk(Monk::IsSerene(true)));
    assert_eq!(one(start(0xC1).u8(2).u8(1).u16(4)), Message::Monk(Monk::Virtue(Some(4))));
    assert_eq!(one(start(0xC1).u8(2).u8(0)), Message::Monk(Monk::Virtue(None)));
    let news = |part: u8, rest: &[u8]| one(start(0x8B).u32(9).u8(part).bytes(rest));
    let icons = vec![Icon { picture: 5, group: 1, count: 0 }];
    assert_eq!(news(0x0E, &[1, 5, 1, 0, 0, 0]), Message::Creature { id: 9, news: News::Icons(icons) });
    assert_eq!(news(0x0B, &[40]), Message::Creature { id: 9, news: News::Mana(40) });
    assert_eq!(news(0x0C, &[1]), Message::Creature { id: 9, news: News::IsNear(true) });
    assert_eq!(news(0x0D, &[4]), Message::Creature { id: 9, news: News::Vocation(4) });
    assert_eq!(news(0x0F, &[1, 1]), Message::Creature { id: 9, news: News::Echo(Some(Echo::Empowered)) });
}

#[test]
fn places_can_be_creatures_and_turns_are_told_apart() {
    assert_eq!(one(Output::default().u8(0x6C).u16(0xFFFF).u32(9)), Message::Removed(Place::Creature(9)));
    let turned = position(Output::default().u8(0x6B), at(1, 2, 7)).u8(1).u16(0x63).u32(9).u8(3).u8(0);
    let place = Place::Tile { at: at(1, 2, 7), index: 1 };
    assert_eq!(one(turned), Message::Turned { place, creature: 9, direction: Direction::West, blocks: false });
}

#[test]
fn effects_of_a_message_share_the_first_tile() {
    let out = position(Output::default().u8(0x83), at(50, 50, 7));
    // One now, one 19 tiles later that waits, and something that comes from the west.
    let out = out.u8(3).u16(5).u8(0).u8(1).u8(19).u8(2).u16(300).u8(3).u16(6).u8(4);
    let out = out.u8(5).u16(7).u8(0xFE).u8(0).u8(2);
    // The second kind of sound says one thing more.
    let out = out.u8(6).u8(3).u16(8).u8(7).u8(1).u8(1).u16(9).u8(7).u8(0).u8(0).u16(9).u8(0);
    let to = at(51, 51, 7);
    assert_eq!(
        one(out),
        Message::Effects(vec![
            Effect::Shown { at: at(50, 50, 7), effect: 5, wait: 0, source: EffectSource::World },
            Effect::Shown { at: to, effect: 6, wait: 300, source: EffectSource::Boss },
            Effect::Flies(Trail { from: at(49, 51, 7), to, missile: 7, source: EffectSource::OtherPlayer }),
            Effect::Sound { at: to, sound: 8, source: SoundSource::Creature, is_late: false },
            Effect::Sound { at: to, sound: 9, source: SoundSource::Own, is_late: true },
            Effect::Sound { at: to, sound: 9, source: SoundSource::World, is_late: false },
        ])
    );
}

#[test]
fn sounds_without_a_place_say_what_they_are() {
    for (kind, message) in [Message::Ambience(25), Message::Music(25), Message::Heard(25)].into_iter().enumerate() {
        assert_eq!(one(Output::default().u8(0x85).u8(kind as u8).u16(25)), message);
    }
}

#[test]
fn an_error_says_where_and_ends_the_package() {
    let mut reader = Reader::default();
    let mut messages = reader.read(&[0x82, 1, 2, 0x04, 0x82, 1, 2], &types);
    assert_eq!(messages.next(), Some(Ok(Message::WorldLight { level: 1, color: 2 })));
    let error = messages.next().unwrap().unwrap_err();
    assert_eq!(error, MessageError { code: 4, at: 3, before: 0x82, problem: MessageProblem::Unknown });
    assert_eq!(messages.next(), None);
    let error = read(&mut reader, &position(Output::default().u8(0x6A), at(1, 2, 7)).u8(1).u16(200).done());
    assert_eq!(error.unwrap_err().problem, MessageProblem::NoItem(200));
}

/// Each of these must end exactly where the next message begins.
#[test]
fn what_is_worn_comes_one_place_at_a_time() {
    let item = Item { id: 101, amount: 50, ..Item::default() };
    let worn = one(Output::default().u8(0x78).u8(10).u16(101).u8(50));
    assert_eq!(worn, Message::Worn { slot: 10, item: Some(item) });
    assert_eq!(one(Output::default().u8(0x79).u8(3)), Message::Worn { slot: 3, item: None });
}

#[test]
fn a_container_comes_with_what_is_in_it() {
    let start = |code: u8| Output::default().u8(code);
    let plain = Item { id: 100, ..Item::default() };
    let coins = |amount| Item { id: 101, amount, ..Item::default() };
    let bag = start(0x6E).u8(2).u16(100).text("Bag").bytes(&[8, 1, 0, 1, 1]).u16(10).u16(8);
    let bag = bag.u8(2).u16(100).u16(101).u8(50).bytes(&[3, 1, 3]).text("Potions").bytes(&[1, 0]);
    let expected = Container {
        window: 2,
        item: plain.clone(),
        name: "Bag".into(),
        capacity: 8,
        has_parent: true,
        can_change: true,
        has_pages: true,
        total: 10,
        first: 8,
        items: vec![plain, coins(50)],
        filter: 3,
        filters: vec![(3, "Potions".into())],
        can_sort: true,
        ..Container::default()
    };
    assert_eq!(one(bag), Message::Container(Box::new(expected)));
    assert_eq!(one(start(0x6F).u8(3)), Message::ContainerClosed(3));
    let inside = |change| Message::Inside { window: 1, change };
    assert_eq!(one(start(0x70).u8(1).u16(3).u16(101).u8(5)), inside(Inside::Added(3, coins(5))));
    assert_eq!(one(start(0x71).u8(1).u16(3).u16(101).u8(5)), inside(Inside::Changed(3, coins(5))));
    assert_eq!(one(start(0x72).u8(1).u16(3).u16(0)), inside(Inside::Removed(3, None)));
    assert_eq!(one(start(0x72).u8(1).u16(3).u16(101).u8(5)), inside(Inside::Removed(3, Some(coins(5)))));
}

#[test]
fn spells_their_waits_and_what_is_carried_are_kept() {
    let start = |code: u8| Output::default().u8(code);
    assert_eq!(one(start(0x2E).u16(2).u16(1).u16(260)), Message::Spells(vec![1, 260]));
    let changes = start(0x60).u16(2).u16(24).u8(0).u32(20u32.wrapping_neg()).u16(24).u8(9).u32(7);
    let change = |part, amount| SpellChange { spell: 24, part, amount };
    let expected = vec![change(SpellPart::Mana, -20), change(SpellPart::Other(9), 7)];
    assert_eq!(one(changes), Message::SpellChanges(expected));
    assert_eq!(one(start(0xA4).u16(24).u32(4_000)), Message::SpellWaits { spell: 24, time: 4_000 });
    assert_eq!(one(start(0xA5).u8(1).u32(2_000)), Message::GroupWaits { group: 1, time: 2_000 });
    assert_eq!(one(start(0xA6).u32(1_000)), Message::UseWaits(1_000));
    let waits = PassiveState::Wait { left: 60, whole: 7_200, runs: true };
    let passive = |state| Message::Passive(Passive { id: 1, state });
    assert_eq!(one(start(0x5E).u8(1).u8(0).u32(60).u32(7_200).u8(1)), passive(waits));
    assert_eq!(one(start(0x5E).u8(1).u8(1).u8(2).u8(3)), passive(PassiveState::Count { left: 2, most: 3 }));
    // Amounts in one, two and four bytes.
    let carried = start(0xF5).u16(3).bytes(&[1, 0, 0, 63]).bytes(&[2, 0, 1, 0x7F, 0xFF]);
    let of = |id, tier, amount| Carried { id, tier, amount };
    let expected = vec![of(1, 0, 63), of(2, 1, 0x3FFF), of(3, 0, 0x01_0203)];
    assert_eq!(one(carried.bytes(&[3, 0, 0, 0x80, 1, 2, 3])), Message::Belongings(expected));
}

#[test]
fn messages_nobody_uses_yet_are_read_to_the_end() {
    let start = |code: u8| Output::default().u8(code);
    let wardrobe = start(0xC8).u16(128).bytes(&[1, 2, 3, 4, 0]).u16(0).bytes(&[0; 4]).u16(0);
    let wardrobe = wardrobe.u16(2).u16(128).text("Citizen").u8(3).u8(0).u16(129).text("Hunter").u8(0).u8(1).u32(7);
    let wardrobe = wardrobe.u16(1).u16(368).text("Widow Queen").u8(0).u16(0).bytes(&[0, 0, 0]);
    let prey = start(0xE8).u8(0).u8(3).u8(2).text("Rat").u16(21).bytes(&[0; 5]).text("Item").u16(0).u16(100);
    let all = [
        wardrobe,
        prey.u32(0).u8(0),
        start(0xD0).u8(0).u16(1).u16(2).text("Quest").text("Mission").text("Do it"),
        start(0x75).u8(9).u16(128).text("Citizen").u8(0),
        start(0xDD).u8(7).u8(1).u16(5).u8(2).bytes(&[0; 8]),
    ];
    for message in all {
        let message = message.done();
        let next = [&message[..], &[0x82, 1, 2]].concat();
        let expected = vec![Message::Later(message[0]), Message::WorldLight { level: 1, color: 2 }];
        assert_eq!(read(&mut Reader::default(), &next), Ok(expected), "{:#04x}", message[0]);
    }
}

#[test]
fn a_mark_for_the_map_comes_with_its_place() {
    let mark = position(Output::default().u8(0xDD).u8(0), at(100, 200, 7)).u8(3).text("Quest").done();
    let expected = Message::MapMark { at: at(100, 200, 7), icon: 3, text: "Quest".into() };
    assert_eq!(read(&mut Reader::default(), &mark), Ok(vec![expected]));
}

/// Good messages cut and changed anywhere, and bytes that never were a message.
#[test]
fn nothing_that_comes_can_break_it() {
    let good = [map(at(100, 200, 7)), rat(position(Output::default().u8(0x6A), at(1, 2, 7)).u8(1)).done()].concat();
    let mut reader = Reader::default();
    for place in 0..good.len() {
        let _ = read(&mut reader, &good[..place]);
        for byte in 0..=255 {
            let mut bad = good.clone();
            bad[place] = byte;
            let _ = read(&mut reader, &bad);
        }
    }
    read(&mut reader, &map(at(100, 200, 7))).unwrap();
    let mut number = 1u32;
    for code in 0..=255 {
        for _ in 0..200 {
            let mut package = vec![code];
            for _ in 0..60 {
                number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                // Small numbers go further, because lists end.
                package.push(if number >> 31 == 0 { (number >> 24) as u8 % 4 } else { (number >> 16) as u8 });
            }
            let _ = read(&mut reader, &package);
        }
    }
    // The ends of the world.
    for center in [at(0, 0, 0), at(u16::MAX, u16::MAX, 15), at(0, u16::MAX, 8)] {
        let _ = read(&mut reader, &map(center));
        for code in 0x65..=0x68 {
            let _ = read(&mut reader, &[code, 0xFF, 0xFF]);
        }
    }
}

#[test]
fn what_is_said_comes_with_its_place() {
    let speech = |mode: u8| Output::default().u8(0xAA).u32(5).text("Ana").u8(0).u16(8).u8(mode);
    let said = |mode, at, channel| {
        let text = "hi".to_owned();
        Message::Speech(Speech { number: 5, who: "Ana".into(), level: 8, mode, at, channel, text })
    };
    assert_eq!(one(position(speech(1), at(1, 2, 7)).text("hi")), said(1, Some(at(1, 2, 7)), None));
    assert_eq!(one(speech(7).u16(3).text("hi")), said(7, None, Some(3)));
    assert_eq!(one(speech(4).text("hi")), said(4, None, None));
    assert!(read(&mut Reader::default(), &speech(99).text("hi").done()).is_err());

    let text = |mode, channel| Message::Text { mode, channel, text: "hi".into() };
    assert_eq!(one(Output::default().u8(0xB4).u8(33).u16(0).text("hi")), text(33, Some(0)));
    assert_eq!(one(Output::default().u8(0xB4).u8(19).text("hi")), text(19, None));
    // What the mana shield took has its own color.
    let hit = position(Output::default().u8(0xB4).u8(23), at(1, 2, 7)).u32(94).u8(180).u32(6).u8(5).text("");
    let amounts = [(94, 180), (6, 5)];
    assert_eq!(one(hit), Message::Amount { mode: 23, at: at(1, 2, 7), amounts, text: String::new() });
    let healed = position(Output::default().u8(0xB4).u8(25), at(1, 2, 7)).u32(9).u8(30).text("");
    let amounts = [(9, 30), (0, 0)];
    assert_eq!(one(healed), Message::Amount { mode: 25, at: at(1, 2, 7), amounts, text: String::new() });
    let visit = Message::ChannelVisit { channel: 1, who: "Ana".into(), event: 1 };
    assert_eq!(one(Output::default().u8(0xF3).u16(1).text("Ana").u8(1)), visit);
}

/// As the server writes 12.5%: how many decimals, and the digits moved up.
fn decimal(out: Output, digits: i32) -> Output {
    out.u8(4).u32((i64::from(digits) + i64::from(i32::MAX)) as u32)
}

#[test]
fn the_numbers_of_the_player_are_all_kept() {
    let out = Output::default().u8(0xA0).u32(150).u32(200).u32(40_050).u32(4_200).u32(0).u16(8).u16(1_234);
    let out = out.u16(100).u16(50).u16(30).u16(150).u32(35).u32(90).u8(100).u16(2_400).u16(110).u16(90).u16(720);
    let Message::Player(player) = one(out.u16(600).u8(1).u32(10).u32(300).u16(25).u16(0).u16(5)) else { panic!() };
    assert_eq!((player.health, player.most_health, player.free_capacity), (150, 200, 40_050));
    assert_eq!((player.level, player.progress, player.mana_shield), (8, 1_234, (10, 300)));
    let rates = Rates {
        base: 100,
        low_level: 50,
        store: Boost { percent: 30, seconds: 600 },
        daily: Boost { percent: 25, seconds: 0 },
        calendar: 5,
        stamina: 150,
    };
    assert_eq!(player.rates, rates);
}

#[test]
fn the_skills_are_read_in_their_order() {
    let mut out = Output::default().u8(0xA1);
    for skill in 0..8 {
        out = out.u16(20 + skill).u16(10 + skill).u16(11 + skill).u16(5_000);
    }
    out = out.u8(1).u8(1).u16(u16::MAX - 1).u32(50_000).u32(47_000).u16(9).u16(77).u8(0);
    out = decimal(out, 2_500).u8(1);
    for digits in [1_250, 300, 1_000, 5_000, 60] {
        out = decimal(out, digits);
    }
    out = decimal(decimal(out.u16(40).u16(30).u16(2), 345), 0).u16(6);
    out = decimal(decimal(out.u8(2).u8(4), -500).u8(5), 800);
    let Message::Skills(skills) = one(decimal(decimal(decimal(out, 217), 0), 100)) else { panic!() };
    assert_eq!(skills.magic, Skill { level: 20, base: 10, loyal: 11, progress: 5_000 });
    assert_eq!((skills.others[0].level, skills.others[6].level), (21, 27));
    assert_eq!((skills.magic_of.clone(), skills.capacity, skills.attack), (vec![(1, -2)], (50_000, 47_000), (77, 0)));
    let parts = [skills.converted.0, skills.life_leech, skills.critical_damage, skills.mitigation, skills.momentum];
    assert_eq!(parts, [0.25, 0.125, 0.5, 0.0345, 0.0217]);
    assert_eq!((skills.reflection, skills.resistances.clone()), (6, vec![(4, -0.05), (5, 0.08)]));
}

#[test]
fn a_death_says_what_it_takes() {
    let died = |package: &[u8]| read(&mut Reader::default(), package);
    let expected = |toll, can_redeem| Ok(vec![Message::Died { toll, can_redeem }]);
    assert_eq!(died(&[0x28, 0, 70, 1]), expected(Toll::Part(70), true));
    assert_eq!(died(&[0x28, 1, 0]), expected(Toll::Blessed, false));
    assert_eq!(died(&[0x28, 2, 0]), expected(Toll::Free, false));
    assert!(died(&[0x28, 3, 0]).is_err() && died(&[0x28, 0, 70]).is_err());
}

#[test]
fn what_a_fight_between_players_costs_is_read() {
    let times = [(100, 0), (50, 2), (0, 3)].map(|(progress, left)| Unjustified { progress, left });
    let unjust = Output::default().u8(0xB7).bytes(&[100, 0, 50, 2, 0, 3, 12]);
    assert_eq!(one(unjust), Message::Unjust(Unjust { times, skull_days: 12 }));
    assert_eq!(one(Output::default().u8(0xB8).u8(4)), Message::OpenFights(4));
    let blessed = |level| Output::default().u8(0x9C).u16(0x102).u8(level);
    assert_eq!(one(blessed(2)), Message::Blessed(Blessed { marks: 0x102, level: BlessedLevel::Gold }));
    assert!(read(&mut Reader::default(), &blessed(4).done()).is_err());

    let all = Output::default().u8(0x9B).u8(2).u16(2).u8(3).u8(1).u16(256).u8(0).u8(0);
    // Everything is lost against players, and a tenth of a small chance against monsters.
    let numbers = all.u8(1).bytes(&[30, 48, 70, 40, 255, 7]).u8(1).u8(0);
    let Message::Blessings(read) = one(numbers.u8(1).u32(9).u8(5).text("Lost")) else { panic!() };
    let blessing = |id, charges, from_store| Blessing { id, charges, from_store };
    let expected = Blessings {
        all: vec![blessing(2, 3, 1), blessing(256, 0, 0)],
        is_promoted: true,
        promotion: 30,
        saved_from_players: (48, 70),
        saved_from_monsters: 40,
        against_players: Chances { container: 100.0, items: 100.0 },
        against_monsters: Chances { container: 7.0, items: 0.7 },
        has_skull: true,
        has_amulet: false,
        past: vec![BlessingEvent { at: 9, is_gain: false, text: "Lost".into() }],
    };
    assert_eq!(*read, expected);
}

#[test]
fn a_trade_has_the_things_of_each_side() {
    let items = vec![Item { id: 100, ..Item::default() }, Item { id: 100, ..Item::default() }];
    for (code, is_theirs) in [(0x7D, false), (0x7E, true)] {
        let out = Output::default().u8(code).text("Ana").u8(2).u16(100).u16(100);
        assert_eq!(one(out), Message::TradeOffer { is_theirs, name: "Ana".into(), items: items.clone() });
    }
    assert_eq!(one(Output::default().u8(0x7F)), Message::TradeClosed);
}

#[test]
fn the_stash_and_the_locker_are_told() {
    let start = |code: u8| Output::default().u8(code);
    assert_eq!(one(start(0x29).u16(2).u16(5).u32(70_000).u16(6).u32(1)), Message::Stash(vec![(5, 70_000), (6, 1)]));
    assert_eq!(one(start(0x2A).u8(1).u8(0)), Message::AtHand { stash: true, market: false });
    // Only what has tiers says its own.
    let stored = one(start(0x94).u16(2).u16(100).u16(7).u16(102).u8(3).u16(1));
    let of = |id, tier, amount| Stored { id, tier, amount };
    assert_eq!(stored, Message::Stored(vec![of(100, 0, 7), of(102, 3, 1)]));
    let item = Item { id: 100, ..Item::default() };
    let out = start(0x99).u16(100).u32(9).u8(1).u16(100).u32(0).u8(0).u8(1).u16(100).u32(40);
    let found = Found { id: 100, tier: 0, depot: (9, vec![item]), inbox: (0, vec![]), stash: 40 };
    assert_eq!(one(out), Message::Found(Box::new(found)));
    assert_eq!(one(start(0x9A)), Message::SearchClosed);
}
