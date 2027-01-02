// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::routine::{KNIFE, STAKE};

const HOME: Position = Position { x: 100, y: 100, z: 7 };
const BESIDE: Position = Position { x: 101, ..HOME };
const CHEESE: u16 = 3607;
const GOLD: u16 = 3031;
const SWORD: u16 = 28_552;
const BOW: u16 = 28_555;
const MINOTAUR: u16 = 4011;
const LATER: u16 = 5969;
const DEMON: u16 = 4097;

const OFF: Routine = Routine {
    eats: false,
    training: Training { is_on: false, from: 95, spell: None },
    exercise: Exercise { is_on: false, weapon: None },
    changes_coins: false,
    skins: false,
    stakes: false,
    returns: false,
};

struct World {
    game: Fake,
    bot: Bot,
    routine: Routine,
    food: u32,
    is_by_hand: bool,
    hunts: bool,
    is_safe: bool,
    is_training: bool,
    target: Option<u32>,
    target_at: Position,
    mana: u32,
    near: Option<Position>,
    far: Option<Position>,
    pile: Option<Pile>,
    corpses: Vec<Corpse>,
    holds: bool,
    now: u64,
}

impl World {
    fn new(routine: Routine) -> Self {
        let mut game = Fake::new();
        game.things.extend([(CHEESE, 5), (KNIFE, 1), (SWORD, 1), (BOW, 1), (GOLD, 250)]);
        Self {
            game,
            bot: Bot::default(),
            routine,
            food: 30,
            is_by_hand: false,
            hunts: false,
            is_safe: true,
            is_training: false,
            target: None,
            target_at: BESIDE,
            mana: 1000,
            near: None,
            far: Some(HOME),
            pile: None,
            corpses: Vec::new(),
            holds: false,
            now: 0,
        }
    }

    /// What it does in this much time, if all of it leaves.
    fn run(&mut self, time: u64) -> Vec<String> {
        let (mut done, end) = (Vec::new(), self.now + time);
        while self.now < end {
            self.now += 100;
            let target = self.target.map(|id| Target { id, at: self.target_at, is_clear: true, is_monster: true });
            let field = Some(Field { target, ..combat::field(&[], None) });
            let view = View {
                mana: (self.mana, 1000),
                is_safe: self.is_safe,
                is_training: self.is_training,
                field,
                ..view(&self.game, 1000, &[])
            };
            let reach = Reach {
                food: self.food,
                is_by_hand: self.is_by_hand,
                hunts: self.hunts,
                loots: self.hunts,
                dummy: &|is_far| if is_far { self.far } else { self.near },
                coins: &|| self.pile,
                corpses: &|| self.corpses.clone(),
            };
            self.holds = self.bot.stays(&self.routine, &view, &reach, self.now);
            assert!(self.bot.decide(&nothing(), &combat::nothing(), &view, self.now).is_empty());
            let Some(doing) = self.bot.idle(&self.routine, &view, &reach, self.now) else { continue };
            self.bot.did(&doing, self.now);
            done.extend(words(&[doing]));
        }
        done
    }
}

fn corpse(item: u16, has_loot: bool) -> Corpse {
    Corpse { at: BESIDE, item, has_loot }
}

fn open(tool: u16, corpse: u16) -> String {
    format!("{:?}", Chore::Open { tool, at: BESIDE, corpse })
}

#[test]
fn it_eats_only_with_little_food_and_not_what_the_server_refuses() {
    let eat = || format!("{:?}", Chore::Eat(CHEESE));
    let mut world = World::new(Routine { eats: true, ..OFF });
    world.food = 60;
    assert!(world.run(5_000).is_empty());
    world.food = 59;
    assert_eq!(world.run(1_000), [eat()]);
    // Nothing of it goes away, so it stops asking for a while.
    assert_eq!(world.run(30_000), [eat(), eat()]);
    assert!(world.run(35_000).is_empty());
    assert!(!world.run(6_000).is_empty());
    // When it goes away it goes on.
    for left in [4, 3, 2, 1] {
        world.game.things.insert(CHEESE, left);
        assert_eq!(world.run(3_000), [eat()], "{left}");
    }
    world.game.things.insert(CHEESE, 0);
    assert!(world.run(3_000).is_empty());
    let view = view(&world.game, 1000, &[]);
    assert_eq!(world.routine.food_obstacle(&view), Some(Obstacle::NoneLeft));
}

#[test]
fn the_mana_that_is_left_over_trains() {
    let game = Fake::new();
    let training = |words: &str| Training { is_on: true, from: 95, spell: Some(game.id(words)) };
    let mut world = World::new(Routine { training: training("exura"), ..OFF });
    world.mana = 949;
    assert!(world.run(1_000).is_empty());
    world.mana = 950;
    assert_eq!(world.run(900), ["exura"]);
    // Who is fighting needs its turn.
    world.target = Some(5);
    assert!(world.run(3_000).is_empty());
    let can = |words: &str| trains(game.spell_of(words).unwrap());
    assert!(["exura", "utevo lux", "utani hur"].into_iter().all(can));
    assert!(!["exura sio", "utito tempo", "exori frigo", "exori"].into_iter().any(can));
    let wrong = Routine { training: training("exori frigo"), ..OFF };
    assert_eq!(wrong.training_obstacle(&view(&game, 1000, &[])), Some(Obstacle::WrongKind));
}

#[test]
fn the_exercise_begins_again_and_nothing_else_ends_it() {
    let exercise = |weapon| Exercise { is_on: true, weapon: Some(weapon) };
    let begins = |weapon, at| format!("{:?}", Chore::Exercise { weapon, at });
    let mut world = World::new(Routine { exercise: exercise(BOW), eats: true, ..OFF });
    world.food = 900;
    assert_eq!(world.run(10_000), [begins(BOW, HOME)]);
    world.is_training = true;
    world.food = 0;
    assert!(world.run(30_000).is_empty());
    (world.is_training, world.food) = (false, 900);
    assert_eq!(world.run(1_000), [begins(BOW, HOME)]);
    // One for near needs the dummy beside the character, and nobody trains outside or while it hunts.
    world.routine.exercise = exercise(SWORD);
    assert!(world.run(20_000).is_empty());
    world.near = Some(BESIDE);
    world.hunts = true;
    assert!(world.run(1_000).is_empty());
    (world.hunts, world.is_safe) = (false, false);
    assert!(world.run(1_000).is_empty());
    world.is_safe = true;
    assert_eq!(world.run(1_000), [begins(SWORD, BESIDE)]);
    assert!(weapons().count() == 24 && is_far(BOW) && !is_far(SWORD));
}

#[test]
fn whole_piles_of_coins_are_changed() {
    let pile = Pile { window: 2, slot: 4, coin: GOLD };
    let change = || format!("{:?}", Chore::Change(pile));
    let mut world = World::new(Routine { changes_coins: true, ..OFF });
    assert!(world.run(1_000).is_empty());
    world.pile = Some(pile);
    assert_eq!(world.run(20_000), vec![change(); 3], "then it rests");
}

#[test]
fn a_corpse_is_used_after_its_loot_is_taken() {
    let mut world = World::new(Routine { skins: true, stakes: true, ..OFF });
    world.corpses = vec![corpse(DEMON, false)];
    assert!(world.run(5_000).is_empty() && !world.holds, "there is no stake");
    world.game.things.insert(STAKE, 1);
    // The player has a while for the loot.
    assert!(world.run(2_000).is_empty() && !world.holds);
    assert_eq!(world.run(900), Vec::<String>::new());
    assert_eq!(world.run(5_000), vec![open(STAKE, DEMON); 2], "no more than twice");
    assert!(!world.holds);
    // The hunt takes the loot first and then stays until it was tried.
    let mut world = World::new(Routine { skins: true, ..OFF });
    world.hunts = true;
    world.corpses = vec![corpse(MINOTAUR, true)];
    assert!(world.run(2_000).is_empty() && !world.holds);
    world.corpses = vec![corpse(LATER, false)];
    world.target = Some(5);
    assert!(world.run(1_000).is_empty());
    world.target_at.x = 104;
    assert_eq!(world.run(1_000), [open(KNIFE, LATER)], "nobody near needs it");
    world.target = None;
    assert!(world.holds);
    world.corpses = vec![corpse(4012, false)];
    assert!(world.run(2_000).is_empty() && !world.holds);
    world.corpses = vec![corpse(MINOTAUR, false)];
    world.is_by_hand = true;
    assert!(world.run(2_000).is_empty());
}
