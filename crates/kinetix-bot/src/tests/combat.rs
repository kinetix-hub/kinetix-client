// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::areas::{Center, area_of};

const OWN: Position = Position { x: 100, y: 100, z: 7 };
const FIREBALL: u16 = 3191;
const SUDDEN_DEATH: u16 = 3155;

pub fn nothing() -> Combat {
    let stance = SpellRow { limit: OFF, spell: None };
    Combat {
        rows: Vec::new(),
        takes_turns: false,
        spares_players: true,
        targets: false,
        prefers: Prefers::Nearest,
        stance,
    }
}

fn at(x: i32, y: i32) -> Position {
    OWN.moved(x, y, 0).unwrap()
}

pub fn monster(id: u32, x: i32, y: i32) -> Monster {
    Monster { id, at: at(x, y), life: 100, is_clear: true }
}

/// With the first of them, or the one with this number, attacked.
pub fn field(monsters: &[Monster], target: Option<u32>) -> Field<'_> {
    let target = monsters.iter().find(|monster| Some(monster.id) == target);
    let target = target.map(|&Monster { id, at, is_clear, .. }| Target { id, at, is_clear, is_monster: true });
    Field { own: OWN, looks: Direction::North, target, monsters, strangers: &[], can_choose: true, is_by_hand: false }
}

fn row(spell: u16, monsters: u32) -> AttackRow {
    AttackRow { is_on: true, spell: Some(spell), mana: 0, monsters }
}

fn rows(game: &Fake, rows: &[(&str, u32)]) -> Combat {
    Combat { rows: rows.iter().map(|(words, monsters)| row(game.id(words), *monsters)).collect(), ..nothing() }
}

fn fight(combat: &Combat, game: &Fake, field: Field<'_>) -> Vec<String> {
    let view = View { field: Some(field), mana: (1800, 2000), ..view(game, 1000, &[]) };
    words(&Bot::default().decide(&super::nothing(), combat, &view, 0))
}

/// The squares that are hit by who looks to the north, one line for each row.
fn drawn(spell: &Spell) -> String {
    let area = area_of(spell);
    let hit = area.placed(OWN, Direction::North, Some(OWN), false).unwrap();
    let hits = |x, y| hit.is_on(at(x, y));
    let line = |y| (-6..=6).map(|x| if hits(x, y) { '#' } else { '.' }).collect::<String>();
    (-8..=6).map(line).filter(|line| line.contains('#')).collect::<Vec<_>>().join("\n")
}

#[test]
fn each_attack_hits_its_squares() {
    let game = Fake::new();
    let of = |words: &str| drawn(game.spell_of(words).unwrap());
    assert_eq!(of("exori"), [".....###....."; 3].join("\n"));
    assert_eq!(of("exevo frigo hur"), "....#####....\n.....###.....\n.....###.....\n......#......");
    assert_eq!(of("exori min"), ".....###.....");
    let ring = of("exevo ulus frigo");
    assert_eq!(ring.lines().nth(4), Some("..###...###.."));
    assert_eq!(ring.lines().next(), Some(".....###....."));
    let winter = of("exevo gran mas frigo");
    assert_eq!((winter.lines().count(), winter.lines().nth(5)), (11, Some(".###########.")));
    let fireball = game.spells.of_rune(FIREBALL).unwrap().0;
    assert_eq!(drawn(fireball).lines().next(), Some(".....###....."));
    assert_eq!(drawn(fireball).matches('#').count(), 37);
    assert_eq!(area_of(game.spell_of("exori frigo").unwrap()).center, Center::Target);
    // Turned to each side.
    let wave = area_of(game.spell_of("exevo frigo hur").unwrap());
    for (x, y) in [(4, 2), (-4, 2), (2, 4), (2, -4)] {
        let hit = wave.placed(OWN, Direction::North, Some(at(x, y)), true).unwrap();
        assert!(hit.is_on(at(x, y)) && !hit.is_on(at(-x, -y)) && !hit.is_on(OWN), "{x} {y}");
    }
    let hit = wave.placed(OWN, Direction::East, None, true).unwrap();
    assert!(hit.is_on(at(1, 0)) && !hit.is_on(at(0, -1)) && !hit.is_on(Position { x: 101, y: 100, z: 6 }));
}

#[test]
fn the_first_row_that_can_go_does() {
    let mut game = Fake::new();
    let combat = rows(&game, &[("exevo gran mas frigo", 3), ("exevo frigo hur", 2), ("exori frigo", 1)]);
    let mob = [monster(1, 0, -3), monster(2, 1, -4), monster(3, 5, 0)];
    assert_eq!(fight(&combat, &game, field(&mob, Some(1))), ["exevo gran mas frigo"]);
    game.waiting.push(game.id("exevo gran mas frigo"));
    let game = game;
    assert_eq!(fight(&combat, &game, field(&mob, Some(1))), ["exevo frigo hur"]);
    assert_eq!(fight(&combat, &game, field(&mob[..1], Some(1))), ["exori frigo"]);
    // Too far, behind something, or nobody at all.
    assert!(fight(&combat, &game, field(&mob, Some(3))).is_empty());
    let hidden = [Monster { is_clear: false, ..mob[0] }];
    assert!(fight(&combat, &game, field(&hidden, Some(1))).is_empty());
    // Without a target, a wave goes to where the character looks.
    assert_eq!(fight(&combat, &game, field(&mob, None)), ["exevo frigo hur"]);
    let looks = Field { looks: Direction::South, ..field(&mob, None) };
    assert!(fight(&combat, &game, looks).is_empty());
    // The mana that the player keeps for the healing.
    let mut saving = combat.clone();
    saving.rows[1].mana = 91;
    assert_eq!(fight(&saving, &game, field(&mob, Some(1))), ["exori frigo"]);
    // Neither in a protection zone nor over the player.
    let safe = View { is_safe: true, field: Some(field(&mob, Some(1))), ..view(&game, 1000, &[]) };
    assert!(Bot::default().decide(&super::nothing(), &combat, &safe, 0).is_empty());
    assert!(fight(&combat, &game, Field { is_by_hand: true, ..field(&mob, Some(1)) }).is_empty());
}

#[test]
fn players_are_spared() {
    let game = Fake::new();
    let combat = rows(&game, &[("exevo frigo hur", 1), ("exori frigo", 1)]);
    let mob = [monster(1, 0, -3)];
    let near = [at(1, -3)];
    let crowded = || Field { strangers: &near, ..field(&mob, Some(1)) };
    assert_eq!(fight(&combat, &game, crowded()), ["exori frigo"]);
    let player = Some(Target { id: 9, at: at(0, -2), is_clear: true, is_monster: false });
    assert!(fight(&combat, &game, Field { target: player, ..crowded() }).is_empty());
    let fierce = Combat { spares_players: false, ..combat };
    assert_eq!(fight(&fierce, &game, crowded()), ["exevo frigo hur"]);
    assert_eq!(fight(&fierce, &game, Field { target: player, monsters: &[], ..crowded() }), ["exori frigo"]);
}

#[test]
fn a_rune_shares_its_turn_with_the_potions() {
    let mut game = Fake::new();
    let rune = |id: u16| game.spells.of_rune(id).unwrap().0.id;
    let combat = Combat { rows: vec![row(rune(FIREBALL), 2), row(rune(SUDDEN_DEATH), 1)], ..nothing() };
    game.things.extend([(SUDDEN_DEATH, 5)]);
    let mob = [monster(1, 4, 0), monster(2, 5, 1)];
    assert_eq!(fight(&combat, &game, field(&mob, Some(1))), ["3155 on 1"]);
    let view = View { field: Some(field(&mob, Some(1))), ..view(&game, 100, &[]) };
    assert_eq!(combat.rows[0].obstacle(&view), Some(Obstacle::NoneLeft));
    assert_eq!(combat.rows[1].obstacle(&View { magic: 14, ..view }), Some(Obstacle::LowMagic));
    game.things.extend([(FIREBALL, 5)]);
    assert_eq!(fight(&combat, &game, field(&mob, Some(1))), ["3191 on 1"]);
    // Life goes first, and a spell goes together.
    let healing = Healing {
        spells: vec![game.row("exura", 90)],
        potions: vec![drink(LIFE_POTION, Watched::Life, 50)],
        ..super::nothing()
    };
    let view = View { field: Some(field(&mob, Some(1))), ..super::view(&game, 100, &[]) };
    assert_eq!(words(&Bot::default().decide(&healing, &combat, &view, 0)), ["exura", "266"]);
    let view = View { field: Some(field(&mob, Some(1))), ..super::view(&game, 800, &[]) };
    assert_eq!(words(&Bot::default().decide(&healing, &combat, &view, 0)), ["exura", "3191 on 1"]);
}

#[test]
fn a_target_is_chosen_only_when_there_is_none() {
    let game = Fake::new();
    let mob = [
        Monster { life: 50, ..monster(1, 1, 0) },
        Monster { life: 10, ..monster(2, 5, 0) },
        Monster { life: 90, ..monster(3, -6, 0) },
        Monster { life: 60, ..monster(4, -6, 1) },
        Monster { life: 60, ..monster(5, -6, 2) },
        Monster { life: 1, is_clear: false, ..monster(6, 0, 1) },
    ];
    let of = |prefers| fight(&Combat { targets: true, prefers, ..nothing() }, &game, field(&mob, None));
    assert_eq!(of(Prefers::Nearest), ["attack 1"]);
    assert_eq!(of(Prefers::Weakest), ["attack 2"]);
    assert_eq!(of(Prefers::Strongest), ["attack 3"]);
    assert_eq!(of(Prefers::Crowded), ["attack 3"]);
    let combat = Combat { targets: true, ..nothing() };
    assert!(fight(&combat, &game, field(&mob, Some(5))).is_empty());
    assert!(fight(&combat, &game, Field { can_choose: false, ..field(&mob, None) }).is_empty());
    assert!(fight(&nothing(), &game, field(&mob, None)).is_empty());
}

#[test]
fn what_does_not_work_is_left_alone() {
    let game = Fake::new();
    let combat = Combat { targets: true, ..rows(&game, &[("exori frigo", 1), ("exori tera", 1)]) };
    let mob = [monster(1, 1, 0), monster(2, 2, 0)];
    let see = |target| View { field: Some(field(&mob, target)), ..view(&game, 1000, &[]) };
    let mut bot = Bot::default();
    let mut act = |target, now| {
        let done = bot.decide(&super::nothing(), &combat, &see(target), now);
        done.iter().for_each(|doing| bot.did(doing, now));
        words(&done)
    };
    assert_eq!(act(None, 0), ["attack 1"]);
    // The server gave it back at once.
    assert_eq!(act(None, 100), ["attack 2"]);
    // It never says that the first spell waits, so after three times the other one has its turn.
    for now in [200, 1_200, 2_200] {
        assert_eq!(act(Some(2), now), ["exori frigo"]);
        assert!(act(Some(2), now + 900).is_empty());
    }
    assert_eq!(act(Some(2), 3_200), ["exori tera"]);
    assert_eq!(act(Some(2), 8_200), ["exori frigo"]);
}

#[test]
fn rows_can_take_turns() {
    let mut game = Fake::new();
    let mut combat = rows(&game, &[("exori frigo", 1), ("exori tera", 1), ("exevo frigo hur", 1)]);
    let mob = [monster(1, 1, 0)];
    let mut bot = Bot::default();
    let mut now = 0;
    let mut round = |combat: &Combat, game: &mut Fake| {
        let mut decide = |game: &Fake, now| {
            let see = View { field: Some(field(&mob, Some(1))), ..view(game, 1000, &[]) };
            bot.decide(&super::nothing(), combat, &see, now)
        };
        let done = decide(game, now);
        done.iter().for_each(|doing| bot.did(doing, now));
        // The server answers, and then all can be cast again.
        game.waiting = game.spells.iter().map(|spell| spell.id).collect();
        let see = View { field: Some(field(&mob, Some(1))), ..view(game, 1000, &[]) };
        assert!(bot.decide(&super::nothing(), combat, &see, now + 10).is_empty());
        game.waiting.clear();
        now += 2_000;
        words(&done).concat()
    };
    assert_eq!([(); 2].map(|()| round(&combat, &mut game)), ["exori frigo", "exori frigo"]);
    combat.takes_turns = true;
    let turns = [(); 3].map(|()| round(&combat, &mut game));
    assert_eq!(turns, ["exori tera", "exevo frigo hur", "exori frigo"]);
}

#[test]
fn a_stance_is_cast_until_it_is_on() {
    let mut game = Fake::new();
    let stance = game.row("utura sio", 1);
    let combat = Combat { stance, ..nothing() };
    let see = |game: &Fake| fight(&combat, game, field(&[], None));
    assert_eq!(see(&game), ["utura sio"]);
    game.kept.push(game.id("utura sio"));
    assert!(see(&game).is_empty() && combat.is_on() && !nothing().is_on());
    let wrong = Combat { stance: game.row("utito tempo", 1), ..nothing() };
    assert_eq!(wrong.stance_obstacle(&view(&game, 1000, &[])), Some(Obstacle::OtherVocation));
    let wrong = Combat { stance: game.row("exori frigo", 1), ..nothing() };
    assert_eq!(wrong.stance_obstacle(&view(&game, 1000, &[])), Some(Obstacle::WrongKind));
    // Only what hurts at once is an attack.
    let attacks: Vec<_> = game.spells.iter().filter(|spell| is_attack(spell)).collect();
    let is_there = |rune: u16| attacks.iter().any(|spell| spell.rune.as_ref().is_some_and(|it| it.id == rune));
    assert!(is_there(FIREBALL) && !is_there(3180) && !is_there(3160));
    assert!(attacks.iter().all(|spell| !is_stance(spell)) && !hits_many(game.spell_of("exori frigo").unwrap()));
}
