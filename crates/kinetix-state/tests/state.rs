// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic, clippy::unwrap_used)]

use kinetix_core::{Direction, Position, View};
use kinetix_protocol::{Creature, Item, Kind, Message, News, Outfit, Place, Thing as Told, Tile};
use kinetix_state::{Mismatch, State, Thing};

const GROUND: u16 = 100;
const DOOR: u16 = 101;
const COIN: u16 = 500;
const HOME: Position = Position { x: 1000, y: 1000, z: 7 };

fn is_below(item: u16) -> bool {
    item < COIN
}

fn item(id: u16) -> Told {
    Told::Item(Item { id, ..Item::default() })
}

fn creature(id: u32, new: Option<(&str, u32)>) -> Told {
    Told::Creature(Box::new(Creature {
        id,
        new: new.map(|(name, forget)| (name.into(), 0, forget)),
        kind: Kind::Player(4),
        health: 100,
        direction: Direction::South,
        outfit: Outfit::default(),
        light: (0, 0),
        speed: 200,
        skull: 0,
        shield: 0,
        bubble: 0,
        frame: 0xFF,
        blocks: true,
    }))
}

fn tiles(center: Position, keep: impl Fn(Position) -> bool) -> Vec<Tile> {
    let view = View { center };
    let near = (0..16).flat_map(|z| (980..1020).flat_map(move |y| (980..1020).map(move |x| Position { x, y, z })));
    near.filter(|at| view.contains(*at) && keep(*at)).map(|at| Tile { at, things: vec![item(GROUND)] }).collect()
}

/// Ground everywhere, a rat on the tile of the player and one to the east.
fn state() -> State {
    let mut state = State::default();
    state.apply(&Message::Map { center: HOME, tiles: tiles(HOME, |_| true) }, &is_below).unwrap();
    for (id, at) in [(1, HOME), (2, east(HOME))] {
        state.apply(&Message::Added { at, index: 1, thing: creature(id, Some(("Rat", 0))) }, &is_below).unwrap();
    }
    state
}

fn east(at: Position) -> Position {
    at.moved(1, 0, 0).unwrap()
}

fn on(state: &State, at: Position) -> Vec<u32> {
    let number = |thing: &Thing| match thing {
        Thing::Item(item) => item.id.into(),
        Thing::Creature(id) => *id,
    };
    state.map().things(at).iter().map(number).collect()
}

/// The map and the creatures must always tell the same.
fn agree(state: &State) {
    let mut seen = 0;
    for (at, things) in state.map().tiles() {
        assert!(things.len() <= 10);
        for thing in things {
            if let Thing::Creature(id) = thing {
                assert_eq!(state.creatures().get(*id).unwrap().at, Some(at), "creature {id}");
                seen += 1;
            }
        }
    }
    let placed = state.creatures().iter().filter(|(_, it)| it.at.is_some_and(|at| !state.map().things(at).is_empty()));
    assert_eq!(placed.count(), seen);
}

#[test]
fn who_moves_goes_over_others_and_under_loose_items() {
    let mut state = state();
    for (index, id) in [(1, DOOR), (3, COIN)] {
        state.apply(&Message::Added { at: east(HOME), index, thing: item(id) }, &is_below).unwrap();
    }
    let from = Place::Tile { at: HOME, index: 1 };
    state.apply(&Message::Moved { from, to: east(HOME) }, &is_below).unwrap();
    assert_eq!(on(&state, HOME), [100]);
    assert_eq!(on(&state, east(HOME)), [100, 101, 2, 1, 500]);
    let moved = state.creatures().get(1).unwrap();
    assert_eq!((moved.at, moved.direction), (Some(east(HOME)), Direction::East));
    state.apply(&Message::Moved { from: Place::Creature(1), to: HOME }, &is_below).unwrap();
    assert_eq!(state.creatures().get(1).unwrap().direction, Direction::West);
    agree(&state);
}

#[test]
fn walking_shows_the_new_edge_and_hides_the_old_one() {
    let mut state = state();
    let far = Position { x: HOME.x - 8, ..HOME };
    state.apply(&Message::Added { at: far, index: 1, thing: creature(3, Some(("Cat", 0))) }, &is_below).unwrap();
    let center = east(HOME);
    let edge = tiles(center, |at| !View { center: HOME }.contains(at));
    assert_eq!(edge.len(), 14 * 8);
    state.apply(&Message::Edge { center, tiles: edge }, &is_below).unwrap();
    assert_eq!(state.map().tiles().count(), 18 * 14 * 8);
    assert!(state.map().things(far).is_empty());
    // Still known, and seen again by its number.
    assert_eq!(state.creatures().get(3).unwrap().at, None);
    state.apply(&Message::Added { at: HOME, index: 2, thing: creature(3, None) }, &is_below).unwrap();
    assert_eq!(state.creatures().get(3).unwrap().name, "Cat");
    agree(&state);
}

#[test]
fn another_floor_starts_from_nothing() {
    let mut state = state();
    let center = Position { z: 8, ..HOME };
    state.apply(&Message::Map { center, tiles: tiles(center, |at| at.z == 8) }, &is_below).unwrap();
    assert_eq!(state.map().tiles().count(), 18 * 14);
    assert!(state.creatures().iter().all(|(_, creature)| creature.at.is_none()));
    agree(&state);
}

#[test]
fn news_change_only_what_they_say() {
    let mut state = state();
    let tell = |state: &mut State, news| state.apply(&Message::Creature { id: 1, news }, &is_below);
    tell(&mut state, News::Health(40)).unwrap();
    tell(&mut state, News::Kind(Kind::Player(0))).unwrap();
    tell(&mut state, News::Frame { stays: false, color: 5 }).unwrap();
    let rat = state.creatures().get(1).unwrap();
    assert_eq!((rat.health, rat.kind, rat.frame, &rat.name[..]), (40, Kind::Player(4), 0xFF, "Rat"));
    let Told::Creature(whole) = creature(1, Some(("King Rat", 1))) else { panic!() };
    tell(&mut state, News::Whole(whole)).unwrap();
    let rat = state.creatures().get(1).unwrap();
    assert_eq!((&rat.name[..], rat.at), ("King Rat", Some(HOME)));
}

#[test]
fn a_new_creature_takes_the_place_of_a_forgotten_one() {
    let mut state = state();
    state.apply(&Message::Added { at: HOME, index: 1, thing: creature(3, Some(("Cat", 2))) }, &is_below).unwrap();
    assert!(state.creatures().get(2).is_none());
    assert_eq!(on(&state, east(HOME)), [100]);
    agree(&state);
}

#[test]
fn a_full_tile_drops_what_is_on_top() {
    let mut state = state();
    for _ in 0..12 {
        state.apply(&Message::Added { at: HOME, index: 1, thing: item(COIN) }, &is_below).unwrap();
    }
    assert_eq!(on(&state, HOME).len(), 10);
    assert_eq!(state.creatures().get(1).unwrap().at, None);
    agree(&state);
}

#[test]
fn what_does_not_fit_is_told() {
    let mut state = state();
    let removed = |place| Message::Removed(place);
    let far = Position { x: 5, ..HOME };
    let cases = [
        (removed(Place::Tile { at: HOME, index: 9 }), Mismatch::NoThing { at: HOME, index: 9 }),
        (removed(Place::Tile { at: far, index: 0 }), Mismatch::OutOfSight(far)),
        (removed(Place::Creature(7)), Mismatch::UnknownCreature(7)),
        (
            Message::Moved { from: Place::Tile { at: HOME, index: 0 }, to: HOME },
            Mismatch::NotACreature { at: HOME, index: 0 },
        ),
        (Message::Added { at: east(HOME), index: 1, thing: creature(1, None) }, Mismatch::TwoPlaces(1)),
        (Message::Added { at: HOME, index: 1, thing: creature(8, None) }, Mismatch::UnknownCreature(8)),
    ];
    for (message, mismatch) in cases {
        assert_eq!(state.apply(&message, &is_below), Err(mismatch));
        agree(&state);
    }
}

/// Orders without any sense, thousands of them.
#[test]
fn it_never_loses_count() {
    let mut state = state();
    let mut number = 7u32;
    let mut random = |most: u32| {
        number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (number >> 8) % most
    };
    let mut center = HOME;
    for turn in 0..60_000 {
        let at = Position { x: center.x + random(20) as u16 - 9, y: center.y + random(3) as u16, z: 7 };
        let to = Position { x: center.x + random(3) as u16, y: center.y, z: 7 };
        let (index, id) = (random(5) as u8, random(40) + 1);
        let new = (random(2) == 0).then(|| ("Rat", random(40)));
        let thing = if random(4) == 0 { item(COIN) } else { creature(id, new) };
        let place = if random(3) == 0 { Place::Creature(id) } else { Place::Tile { at, index } };
        let message = match random(8) {
            0 | 1 => Message::Added { at, index, thing },
            2 => Message::Removed(place),
            3 => Message::Changed { place, thing },
            4 | 5 => Message::Moved { from: place, to },
            6 => Message::Tile(Tile { at, things: vec![item(GROUND), thing] }),
            _ if random(20) == 0 => {
                center = Position { x: 1000 + random(9) as u16, y: 1000, z: 7 };
                Message::Edge { center, tiles: Vec::new() }
            }
            _ => Message::Creature { id, news: News::Health(1) },
        };
        let _ = state.apply(&message, &is_below);
        if turn % 50 == 0 {
            agree(&state);
        }
    }
}
