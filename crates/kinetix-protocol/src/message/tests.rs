// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::bytes::Output;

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

    // A player the client knows, who looks like an item.
    let known = place(Output::default()).u16(0x62).u32(8).u8(50).u8(0).u16(0).u16(100).u16(0);
    let known = known.bytes(&[0, 0]).u16(200).bytes(&[0, 0, 0, 0]).bytes(&[0, 4]).bytes(&[0, 0xFF, 0, 0]);
    let Message::Added { thing: Thing::Creature(known), .. } = one(known) else { panic!() };
    assert_eq!((known.new, known.kind, known.outfit.item), (None, Kind::Player(4), 100));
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
    let out = out.u8(3).u16(5).u8(0).u8(1).u8(19).u8(2).u16(300).u8(3).u16(6).u8(0);
    let out = out.u8(5).u16(7).u8(0xFE).u8(0).u8(0).u8(0);
    let to = at(51, 51, 7);
    assert_eq!(
        one(out),
        Message::Effects(vec![
            Effect::Shown { at: at(50, 50, 7), effect: 5, wait: 0 },
            Effect::Shown { at: to, effect: 6, wait: 300 },
            Effect::Flies(Trail { from: at(49, 51, 7), to, missile: 7 }),
        ])
    );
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
fn messages_nobody_uses_yet_are_read_to_the_end() {
    let start = |code: u8| Output::default().u8(code);
    let container = start(0x6E).u8(0).u16(100).text("Bag").bytes(&[8, 0, 0, 1, 0]).u16(2).u16(0);
    let container = container.u8(2).u16(100).u16(101).u8(50).bytes(&[0, 0, 0, 0]);
    let wardrobe = start(0xC8).u16(128).bytes(&[1, 2, 3, 4, 0]).u16(0).bytes(&[0; 4]).u16(0);
    let wardrobe = wardrobe.u16(2).u16(128).text("Citizen").u8(3).u8(0).u16(129).text("Hunter").u8(0).u8(1).u32(7);
    let wardrobe = wardrobe.u16(1).u16(368).text("Widow Queen").u8(0).u16(0).bytes(&[0, 0, 0]);
    let prey = start(0xE8).u8(0).u8(3).u8(2).text("Rat").u16(21).bytes(&[0; 5]).text("Item").u16(0).u16(100);
    let all = [
        container,
        start(0x72).u8(0).u16(3).u16(0),
        start(0x72).u8(0).u16(3).u16(101).u8(5),
        wardrobe,
        prey.u32(0).u8(0),
        start(0xCD).u16(2).u16(100).u32(1).u32(0).u16(102).u8(1).u32(1).u32(0),
        // Amounts in one, two and four bytes.
        start(0xF5).u16(3).bytes(&[1, 0, 0, 63]).bytes(&[1, 0, 0, 64, 1]).bytes(&[1, 0, 0, 128, 0, 0, 1]),
        start(0xD0).u8(0).u16(1).u16(2).text("Quest").text("Mission").text("Do it"),
        start(0x75).u8(9).u16(128).text("Citizen").u8(0),
        start(0xDD).u8(7).u8(1).u16(5).u8(2).bytes(&[0; 8]),
        start(0xC1).u8(2).u8(1).u16(4),
        start(0xC1).u8(1).u8(1),
        start(0xEE).u8(0x1E).u32(5),
        start(0xEE).u8(0).u32(5).u32(0),
    ];
    for message in all {
        let message = message.done();
        let next = [&message[..], &[0x82, 1, 2]].concat();
        let expected = vec![Message::Later(message[0]), Message::WorldLight { level: 1, color: 2 }];
        assert_eq!(read(&mut Reader::default(), &next), Ok(expected), "{:#04x}", message[0]);
    }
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
    let visit = Message::ChannelVisit { channel: 1, who: "Ana".into(), event: 1 };
    assert_eq!(one(Output::default().u8(0xF3).u16(1).text("Ana").u8(1)), visit);
}
