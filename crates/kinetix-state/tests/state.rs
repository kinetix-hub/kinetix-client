// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic, clippy::unwrap_used)]

use kinetix_core::{Direction, Position, View};
use kinetix_protocol::{
    Carried, Container, Creature, Echo, Icon, Inside, Item, Kind, Message, Monk, News, Outfit, Place, SpellChange,
    SpellPart, Thing as Told, Tile,
};
use kinetix_state::{Conditions, Mismatch, State, Thing};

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
        icons: vec![Icon { picture: 1, group: 0, count: 3 }],
        echo: None,
        skull: 0,
        shield: 0,
        bubble: 0,
        frame: 0xFF,
        closeness: kinetix_protocol::Closeness::default(),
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
    tell(&mut state, News::Echo(Some(Echo::Warden))).unwrap();
    let rat = state.creatures().get(1).unwrap();
    assert_eq!((rat.health, rat.kind, rat.frame, &rat.name[..]), (40, Kind::Player(4), 0xFF, "Rat"));
    assert_eq!((rat.icons.len(), rat.echo), (1, Some(Echo::Warden)));
    tell(&mut state, News::Icons(Vec::new())).unwrap();
    assert!(state.creatures().get(1).unwrap().icons.is_empty());
    let Told::Creature(whole) = creature(1, Some(("King Rat", 1))) else { panic!() };
    tell(&mut state, News::Whole(whole)).unwrap();
    let rat = state.creatures().get(1).unwrap();
    assert_eq!((&rat.name[..], rat.at), ("King Rat", Some(HOME)));
}

#[test]
fn conditions_come_in_parts() {
    let mut state = state();
    let told = [
        Message::Conditions { marks: 1 << 6, taint: 2 },
        Message::Rests(true),
        Message::Monk(Monk::Harmony(3)),
        Message::Monk(Monk::IsSerene(true)),
        Message::Monk(Monk::Virtue(Some(275))),
        Message::Conditions { marks: 1, taint: 0 },
    ];
    for message in told {
        state.apply(&message, &is_below).unwrap();
    }
    let expected = Conditions { marks: 1, taint: 0, rests: true, harmony: 3, is_serene: true, virtue: Some(275) };
    assert_eq!(*state.conditions(), expected);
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

#[test]
fn a_container_follows_what_goes_in_and_out() {
    let mut state = State::default();
    let thing = |id| Item { id, ..Item::default() };
    let seen = |state: &State| -> (u16, Vec<u16>) {
        let bag = state.containers().get(1).unwrap();
        (bag.total, bag.items.iter().map(|item| item.id).collect())
    };
    let inside = |change| Message::Inside { window: 1, change };
    let added = inside(Inside::Added(0, thing(9)));
    assert_eq!(state.apply(&added, &is_below), Err(Mismatch::NoContainer(1)));
    // The second page of a bag with three places.
    let bag = Container { window: 1, capacity: 3, has_pages: true, total: 5, first: 3, ..Container::default() };
    let bag = Container { items: vec![thing(4), thing(5)], ..bag };
    state.apply(&Message::Container(Box::new(bag.clone())), &is_below).unwrap();
    assert_eq!(state.containers().free_window(), 0);
    for (change, expected) in [
        (Inside::Added(3, thing(9)), (6, vec![9, 4, 5])),
        (Inside::Added(4, thing(8)), (7, vec![9, 8, 4])),
        // Of the next page.
        (Inside::Added(6, thing(7)), (8, vec![9, 8, 4])),
        (Inside::Removed(7, None), (7, vec![9, 8, 4])),
        (Inside::Removed(3, Some(thing(5))), (6, vec![8, 4, 5])),
        (Inside::Changed(5, thing(6)), (6, vec![8, 4, 6])),
    ] {
        state.apply(&inside(change), &is_below).unwrap();
        assert_eq!(seen(&state), expected);
    }
    for change in [Inside::Removed(1, None), Inside::Changed(1, thing(1)), Inside::Added(2, thing(1))] {
        assert!(matches!(state.apply(&inside(change), &is_below), Err(Mismatch::NothingInside { window: 1, .. })));
    }
    let far = Container { window: 16, ..bag };
    assert_eq!(state.apply(&Message::Container(Box::new(far)), &is_below), Err(Mismatch::NoContainer(16)));
    state.apply(&Message::ContainerClosed(1), &is_below).unwrap();
    assert!(state.containers().get(1).is_none());
}

#[test]
fn spells_and_belongings_are_the_last_ones_told() {
    let mut state = State::default();
    let mut hears = |message| state.apply(&message, &is_below).unwrap();
    hears(Message::Spells(vec![1, 2]));
    hears(Message::Spells(vec![2, 3]));
    let change = |spell, part, amount| SpellChange { spell, part, amount };
    hears(Message::SpellChanges(vec![change(3, SpellPart::Mana, 9)]));
    hears(Message::SpellChanges(vec![change(2, SpellPart::Mana, -5), change(2, SpellPart::Mana, -3)]));
    let of = |id, tier, amount| Carried { id, tier, amount };
    hears(Message::Belongings(vec![of(9, 0, 1)]));
    hears(Message::Belongings(vec![of(COIN, 0, 7), of(COIN, 2, u32::MAX), of(COIN + 1, 0, 4)]));
    assert_eq!([1, 2, 3].map(|spell| state.knows(spell)), [false, true, true]);
    assert_eq!((state.change_of(2, SpellPart::Mana), state.change_of(3, SpellPart::Mana)), (-8, 0));
    assert_eq!((state.carried(COIN, Some(0)), state.carried(COIN, Some(1)), state.carried(9, None)), (7, 0, 0));
    assert_eq!((state.carried(COIN, None), state.carried(COIN + 1, None)), (u32::MAX, 4));
}

#[test]
fn what_is_worn_follows_the_server() {
    let mut state = State::default();
    let coin = Item { id: COIN, amount: 3, ..Item::default() };
    let mut tell = |slot, item| state.apply(&Message::Worn { slot, item }, &is_below).map(|_| state.worn(3).cloned());
    assert_eq!(tell(3, Some(coin.clone())).unwrap(), Some(coin.clone()));
    // A place that does not exist changes nothing.
    assert_eq!(tell(200, Some(coin.clone())).unwrap(), Some(coin));
    assert_eq!(tell(3, None).unwrap(), None);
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

#[test]
fn who_may_look_closely_at_whom_is_kept() {
    use kinetix_protocol::Closeness;

    let mut state = state();
    let told =
        |player, may_look| Message::Closeness { player, closeness: Closeness { may_look, ..Closeness::default() } };
    let known = state.creatures().iter().next().unwrap().0;
    state.apply(&told(known, true), &is_below).unwrap();
    assert!(state.creatures().get(known).unwrap().closeness.may_look);
    assert!(state.apply(&told(999_999, true), &is_below).is_err());
}
