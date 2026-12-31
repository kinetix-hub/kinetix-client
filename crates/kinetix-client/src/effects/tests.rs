// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

const HERE: Position = Position { x: 100, y: 100, z: 7 };
/// As they are numbered in the files of the tests.
const TWICE: u16 = 5;
const ENDLESS: u16 = 6;

/// An effect of two phases of 100 ms that is seen twice, another without an end, and a missile.
fn files() -> Appearances {
    let field = |number: u8, inside: &[u8]| [&[number << 3 | 2, inside.len() as u8], inside].concat();
    let phase = field(6, &[8, 100, 16, 100]);
    let thing = |kind: u8, id: u8, animation: &[u8]| {
        let sprites = [animation, &[40, 11, 40, 12]].concat();
        field(kind, &[vec![8, id], field(2, &field(3, &sprites))].concat())
    };
    let animation = |more: &[u8]| field(6, &[more, &phase, &phase].concat());
    let twice = thing(3, 5, &animation(&[32, 1, 40, 2]));
    let endless = thing(3, 6, &animation(&[32, 0]));
    Appearances::read(&[twice, endless, thing(4, 7, &[])].concat()).unwrap()
}

fn hear(effects: &mut Effects, message: Message, now: u64) {
    effects.hear(&message, now, &files(), |_| 8);
}

fn shown(effect: u16, wait: u16, source: EffectSource) -> Effect {
    Effect::Shown { at: HERE, effect, wait, source }
}

fn at(effects: &mut Effects, now: u64) -> Vec<(u16, Option<u64>)> {
    effects.settle(now);
    effects.at(HERE).map(|passing| (passing.effect, passing.age)).collect()
}

#[test]
fn effects_begin_after_their_wait_and_end_with_their_pictures() {
    let mut effects = Effects::default();
    let all = vec![
        shown(TWICE, 0, EffectSource::Own),
        shown(TWICE, 50, EffectSource::World),
        shown(ENDLESS, 0, EffectSource::World),
        // There is no such one.
        shown(99, 0, EffectSource::World),
    ];
    hear(&mut effects, Message::Effects(all), 1000);
    assert_eq!(at(&mut effects, 1010), [(TWICE, Some(10)), (TWICE, None), (ENDLESS, Some(10))]);
    assert_eq!(effects.next_change(), Some(40));
    assert_eq!(at(&mut effects, 1400), [(TWICE, Some(350)), (ENDLESS, Some(400))]);
    assert_eq!(at(&mut effects, 90_000), [(ENDLESS, Some(89_000))]);
    assert!(effects.next_change().is_none() && effects.at(Position { x: 101, ..HERE }).next().is_none());
    hear(&mut effects, Message::EffectEnded { at: HERE, effect: ENDLESS }, 90_000);
    assert!(at(&mut effects, 90_000).is_empty());
}

#[test]
fn what_the_player_does_not_want_is_not_seen() {
    let mut effects = Effects::default();
    effects.wanted = Seen { own: 0.0, creatures: 0.5, amounts: false, ..effects.wanted };
    let trail = Trail { from: HERE, to: Position { x: 103, ..HERE }, missile: 7, source: EffectSource::Own };
    let all = vec![shown(TWICE, 0, EffectSource::Own), shown(TWICE, 0, EffectSource::Creature), Effect::Flies(trail)];
    hear(&mut effects, Message::Effects(all), 0);
    hear(&mut effects, Message::Amount { mode: 23, at: HERE, amounts: [(5, 180); 2], text: String::new() }, 0);
    effects.settle(0);
    assert_eq!(effects.at(HERE).map(|passing| passing.opacity).collect::<Vec<_>>(), [0.5]);
    assert!(effects.missiles().is_empty() && effects.numbers().next().is_none());
}

#[test]
fn what_flies_goes_from_one_tile_to_the_other() {
    let mut effects = Effects::default();
    let to = Position { x: 104, y: 101, z: 7 };
    let trail = Trail { from: HERE, to, missile: 7, source: EffectSource::World };
    // It has nowhere to go.
    let still = Trail { to: HERE, ..trail };
    hear(&mut effects, Message::Effects(vec![Effect::Flies(trail), Effect::Flies(still)]), 0);
    effects.settle(300);
    // A little more than four tiles take the time of four.
    let middle = Missile { missile: 7, side: (2, 1), floor: 7, at: (3192.0 + 64.0, 3192.0 + 16.0), opacity: 1.0 };
    assert_eq!((effects.missiles(), effects.next_change()), (&[middle][..], Some(0)));
    effects.settle(600);
    assert!(effects.missiles().is_empty() && effects.next_change().is_none());
}

#[test]
fn each_way_has_its_picture() {
    let ways = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (5, 1), (-5, 1), (1, -5)];
    let sides = ways.map(|(across, down)| side(across as f32, down as f32));
    let known = [(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2), (2, 2), (2, 1), (0, 1), (1, 0)];
    assert_eq!(sides, known);
}

#[test]
fn numbers_of_the_same_color_that_come_together_are_one() {
    let mut effects = Effects::default();
    let amount = |amounts| Message::Amount { mode: 23, at: HERE, amounts, text: String::new() };
    hear(&mut effects, amount([(10, 180), (3, 215)]), 0);
    hear(&mut effects, amount([(5, 180), (0, 0)]), 99);
    hear(&mut effects, amount([(7, 180), (0, 0)]), 100);
    effects.settle(500);
    let numbers = effects.numbers().map(|number| (number.amount, number.color, number.part)).collect::<Vec<_>>();
    assert_eq!(numbers, [(15, [255, 0, 0], 0.5), (3, [255; 3], 0.5), (7, [255, 0, 0], 0.4)]);
    assert_eq!(effects.numbers().next().unwrap().place, (8.0, 0.0));
    effects.settle(1050);
    assert_eq!(effects.numbers().count(), 1);
}

#[test]
fn nothing_grows_without_end() {
    let mut effects = Effects::default();
    let trail = Trail { from: HERE, to: Position { x: 101, ..HERE }, missile: 7, source: EffectSource::World };
    for number in 0..2000 {
        let all = vec![shown(ENDLESS, 0, EffectSource::World), Effect::Flies(trail)];
        hear(&mut effects, Message::Effects(all), number * 200);
        let amounts = [(1, 180), (0, 0)];
        hear(&mut effects, Message::Amount { mode: 25, at: HERE, amounts, text: String::new() }, number * 200);
    }
    assert_eq!(
        (effects.shown.len(), effects.flying.len(), effects.rising.len()),
        (MOST_EFFECTS, MOST_MISSILES, MOST_AMOUNTS)
    );
}
