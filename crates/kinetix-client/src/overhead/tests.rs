// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::Position;
use kinetix_protocol::{Message, Monk, News, Player, Standing, Thing, Tile};

use super::*;
use crate::arguments::Arguments;
use crate::map::SEEN;
use crate::stage::Stage;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const OWN: u32 = 1;
const OTHER: u32 = 2;
const HOME: Position = Position { x: 100, y: 100, z: 7 };

fn stage() -> Stage {
    let given = ["--root", PROJECT].map(str::to_owned);
    let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
    stage.set_view(1366, 768, 1.0);
    stage
}

fn told(id: u32, name: &str, kind: Kind) -> Thing {
    let outfit = kinetix_protocol::Outfit { look: 128, ..Default::default() };
    Thing::Creature(Box::new(kinetix_protocol::Creature {
        id,
        new: Some((name.into(), 0, 0)),
        kind,
        health: 100,
        direction: kinetix_core::Direction::South,
        outfit,
        light: (0, 0),
        speed: 200,
        icons: vec![FIENDISH, Icon { picture: 1, group: 0, count: 3 }, Icon { picture: 200, group: 9, count: 1 }],
        echo: None,
        skull: 3,
        shield: 7,
        bubble: 1,
        frame: 0xFF,
        closeness: kinetix_protocol::Closeness::default(),
        blocks: true,
    }))
}

fn state(kind: Kind) -> State {
    let mut state = State::default();
    let greeting = kinetix_protocol::Greeting {
        player: OWN,
        beat: 50,
        speed: [857.36, 261.29, -4795.01],
        changes_pvp_frame: false,
        has_expert_mode: false,
        store_images: String::new(),
        coins_in_a_pack: 25,
        chooses_who_finds: false,
    };
    let things = vec![told(OWN, "Ana", Kind::Player(8)), told(OTHER, "Rat", kind)];
    hear(&mut state, Message::Greeting(greeting));
    hear(&mut state, Message::Map { center: HOME, tiles: vec![Tile { at: HOME, things }] });
    hear(&mut state, Message::Player(Player { mana: 30, most_mana: 60, ..Player::default() }));
    state
}

fn hear(state: &mut State, message: Message) {
    state.apply(&message, &|_| false).unwrap();
}

fn spot(creature: u32) -> Spot {
    Spot { creature, at: Point { x: 100.0, y: 100.0 }, is_covered: false, light: 255 }
}

/// How much was painted for these, which is nothing for who has nothing over it.
fn painted(overhead: &mut Overhead, stage: &mut Stage, state: &State, spots: &[Spot], now: Instant) -> usize {
    let mut count = 0;
    stage.paint(|mut over| {
        let before = over.list.len();
        overhead.paint(&mut over, spots, Rect::new(0.0, 0.0, SEEN.width, SEEN.height), state, now);
        count = over.list.len() - before;
    });
    count
}

fn kinds(stage: &mut Stage, state: &State, creature: u32) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    stage.paint(|over| {
        let of = state.creatures().get(creature).unwrap();
        let shown = Shown { creature: of, is_own: creature == OWN, color: Color::WHITE, glow: None };
        kinds.extend(bars(&over, &shown, state, Marks::default().own).iter().map(|bar| match bar {
            Bar::Part(width, ..) if *width == SERENE => "serene",
            Bar::Part(..) => "part",
            Bar::Shield(..) => "shield",
            Bar::Harmony(..) => "harmony",
        }));
    });
    kinds
}

#[test]
fn only_the_own_character_shows_more_than_its_life() {
    let (mut stage, mut state) = (stage(), state(Kind::Monster));
    assert_eq!(kinds(&mut stage, &state, OTHER), ["part"]);
    assert_eq!(kinds(&mut stage, &state, OWN), ["part", "part"]);
    // The place of the shield is kept for who can have one.
    hear(&mut state, Message::Standing(Standing { has_premium: true, vocation: 1, has_shield: true, has_prey: true }));
    assert_eq!(kinds(&mut stage, &state, OWN), ["part", "shield", "part"]);
    let player = Player { mana_shield: (10, 100), mana: 30, most_mana: 60, ..Player::default() };
    hear(&mut state, Message::Player(player));
    hear(
        &mut state,
        Message::Standing(Standing { has_premium: true, vocation: MONK, has_shield: false, has_prey: true }),
    );
    hear(&mut state, Message::Monk(Monk::Harmony(200)));
    assert_eq!(kinds(&mut stage, &state, OWN), ["part", "shield", "part", "harmony", "serene"]);
    assert_eq!(kinds(&mut stage, &state, OTHER), ["part"]);
}

#[test]
fn an_npc_has_no_bars() {
    let (mut stage, state) = (stage(), state(Kind::Npc));
    assert_eq!(kinds(&mut stage, &state, OTHER), [""; 0]);
}

#[test]
fn who_is_dead_unknown_or_invisible_has_nothing_over_it() {
    let (mut stage, mut state) = (stage(), state(Kind::Monster));
    let (mut overhead, now) = (Overhead::default(), Instant::now());
    assert!(painted(&mut overhead, &mut stage, &state, &[spot(OTHER)], now) > 0);
    assert_eq!(painted(&mut overhead, &mut stage, &state, &[spot(99)], now), 0);
    for id in [OWN, OTHER] {
        hear(&mut state, Message::Creature { id, news: News::Outfit(Default::default()) });
    }
    assert_eq!(painted(&mut overhead, &mut stage, &state, &[spot(OTHER)], now), 0);
    assert!(painted(&mut overhead, &mut stage, &state, &[spot(OWN)], now) > 0);
    hear(&mut state, Message::Creature { id: OWN, news: News::Health(0) });
    assert_eq!(painted(&mut overhead, &mut stage, &state, &[spot(OWN)], now), 0);
}

#[test]
fn the_color_says_the_life_the_light_and_what_covers() {
    let (mut stage, state) = (stage(), state(Kind::Monster));
    stage.paint(|over| {
        let own = state.creatures().get(OWN).unwrap();
        let color = |spot: Spot, is_own| {
            let color = color_of(&over, own, &spot, is_own);
            (color.red, color.green, color.blue)
        };
        assert_eq!(color(spot(OWN), true), (0, 0xC0, 0));
        assert_eq!(color(Spot { is_covered: true, ..spot(OWN) }, true), (0x60, 0x60, 0x60));
        assert_eq!(color(Spot { light: 0, ..spot(OWN) }, false), (0, 0, 0));
        assert_eq!(color(Spot { light: 0, ..spot(OWN) }, true), (0, 76, 0));
    });
}

#[test]
fn nothing_leaves_the_map() {
    let place = Rect::new(10.0, 20.0, 100.0, 50.0);
    assert_eq!(held(Rect::new(0.0, 0.0, 30.0, 10.0), place), Rect::new(10.0, 20.0, 30.0, 10.0));
    assert_eq!(held(Rect::new(100.0, 68.0, 30.0, 10.0), place), Rect::new(80.0, 60.0, 30.0, 10.0));
    // What is larger than the map begins where it begins.
    assert_eq!(held(Rect::new(50.0, 30.0, 300.0, 10.0), place).x, 10.0);
}

#[test]
fn what_blinks_asks_to_be_painted_again() {
    let mut overhead = Overhead::default();
    let now = Instant::now();
    assert_eq!(
        [0, 499, 500, 999, 1_000].map(|ms| overhead.blink(now + Duration::from_millis(ms))),
        [false, false, true, true, false]
    );
    assert_eq!(overhead.wake_at(), Some(now + Duration::from_millis(1_500)));
    assert!(!overhead.is_due(now) && overhead.is_due(now + Duration::from_secs(2)));
}

#[test]
fn letters_of_who_left_are_forgotten() {
    let (mut stage, state) = (stage(), state(Kind::Monster));
    let mut overhead = Overhead::default();
    stage.paint(|mut over| {
        for number in 0..=MOST_WRITTEN {
            overhead.write(&mut over, &number.to_string());
        }
    });
    let now = Instant::now();
    for _ in 0..3 {
        painted(&mut overhead, &mut stage, &state, &[spot(OTHER)], now);
    }
    assert!(overhead.written.len() < 5);
}

#[test]
fn only_what_the_player_wants_is_over_a_creature() {
    let (mut stage, state) = (stage(), state(Kind::Monster));
    let all = Marks::default().own;
    let mut parts = |wanted: Lines| {
        let mut count = 0;
        stage.paint(|over| {
            let of = state.creatures().get(OWN).unwrap();
            let shown = Shown { creature: of, is_own: true, color: Color::WHITE, glow: None };
            count = bars(&over, &shown, &state, wanted).len();
        });
        count
    };
    assert_eq!(
        [parts(all), parts(Lines { mana: false, ..all }), parts(Lines { health: false, mana: false, ..all })],
        [2, 1, 0]
    );

    let none = Lines { name: false, health: false, mana: false, harmony: false, marks: false };
    let mut others = Overhead::new(Marks { others: none, ..Marks::default() });
    let now = Instant::now();
    assert_eq!(painted(&mut others, &mut stage, &state, &[spot(OTHER)], now), 0);
    assert!(painted(&mut others, &mut stage, &state, &[spot(OWN)], now) > 0);
}
