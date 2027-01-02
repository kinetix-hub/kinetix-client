// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::Way;

use super::combat::monster;
use super::*;

const HOME: Position = Position { x: 100, y: 100, z: 7 };
/// How long a step takes, and how often the bot looks.
const STEP: u64 = 300;
const TICK: u64 = 100;

fn at(x: i32, y: i32) -> Position {
    HOME.moved(x, y, 0).unwrap()
}

fn walk(x: i32, y: i32) -> Step {
    Step::Walk(at(x, y))
}

pub const NOTHING: Supply = Supply { item: None, least: 0, most: 0 };

pub fn all() -> Hunt {
    let supplies = Supplies { rows: [NOTHING; MOST_SUPPLIES], minds_capacity: false, capacity: 0 };
    Hunt { is_on: true, fights: true, monsters: 1, loots: true, repeats: false, crosses: false, supplies }
}

/// Nothing of a town is there.
fn nowhere() -> Town<'static> {
    Town {
        npc: &|_| None,
        partners: &[],
        answers: 0,
        shop: None,
        money: (0, 0),
        capacity: 0,
        loot: &Vec::new,
        has_stash: false,
        bags: &Vec::new,
    }
}

/// A flat world where the character goes to wherever it is sent.
struct World {
    hunt: Hunt,
    route: Vec<Step>,
    hunter: Hunter,
    own: Position,
    goal: Option<Position>,
    is_held: bool,
    is_by_hand: bool,
    has_targets: bool,
    target: Option<u32>,
    monsters: Vec<Monster>,
    corpses: Vec<(Position, usize)>,
    holds: bool,
    ready: Ready,
    tools: u32,
    now: u64,
    acts: Vec<Act>,
}

impl World {
    fn new(route: Vec<Step>) -> Self {
        Self {
            hunt: all(),
            hunter: Hunter::begin(&route, HOME).unwrap(),
            route,
            own: HOME,
            goal: None,
            is_held: false,
            is_by_hand: false,
            has_targets: true,
            target: None,
            monsters: Vec::new(),
            corpses: Vec::new(),
            holds: false,
            ready: Ready::Yes,
            tools: 1,
            now: 0,
            acts: Vec::new(),
        }
    }

    fn run(&mut self, time: u64) -> Vec<Act> {
        let end = self.now + time;
        while self.now < end {
            self.now += TICK;
            if self.now.is_multiple_of(STEP)
                && !self.is_held
                && let Some(goal) = self.goal
            {
                let near = |from: u16, to: u16| (i32::from(to) - i32::from(from)).signum();
                self.own = self.own.moved(near(self.own.x, goal.x), near(self.own.y, goal.y), 0).unwrap();
            }
            let (ready, tools) = (self.ready, self.tools);
            let land = Land {
                own: self.own,
                is_by_hand: self.is_by_hand,
                is_safe: false,
                has_targets: self.has_targets,
                target: self.target,
                monsters: &self.monsters,
                corpses: &self.corpses,
                holds: self.holds,
                ready: &|_| ready,
                amount: &|_| tools,
                town: &nowhere(),
            };
            let Some(act) = self.hunter.decide(&self.hunt, &self.route, &land, self.now) else { continue };
            match act {
                Act::Go { to, .. } | Act::Loot { at: to } => self.goal = Some(to),
                _ => self.goal = None,
            }
            self.hunter.did(&act, self.own, self.now);
            self.acts.push(act);
        }
        std::mem::take(&mut self.acts)
    }
}

fn go(x: i32, y: i32) -> Act {
    Act::Go { to: at(x, y), crosses: false }
}

#[test]
fn it_walks_the_route_and_ends_or_begins_again() {
    let route = vec![walk(0, 0), walk(8, 0), Step::Label("a".into()), Step::Wait(2), walk(8, 6)];
    let mut world = World::new(route);
    assert_eq!(world.run(2_600), [go(8, 0)]);
    assert_eq!((world.own, world.hunter.point(), world.hunter.phase()), (at(8, 0), 3, Phase::Waiting));
    assert_eq!(world.run(6_000), [go(8, 6)]);
    assert_eq!((world.own, world.hunter.ended()), (at(8, 6), Some(Ended::Finished)));
    // The points of a loop are passed without stopping on each one.
    let mut world = World::new(vec![walk(0, 0), walk(8, 0), walk(8, 8), walk(0, 8)]);
    world.hunt.repeats = true;
    let goes = world.run(20_000);
    assert_eq!(goes.get(..5).unwrap(), [go(8, 0), go(8, 8), go(0, 8), go(0, 0), go(8, 0)]);
    assert_eq!(world.hunter.ended(), None);
}

#[test]
fn it_begins_at_the_nearest_point_of_the_floor() {
    let far = |x| Step::Walk(at(x, 0));
    let below = Step::Walk(Position { z: 8, ..HOME });
    let point = |route: &[Step]| Hunter::begin(route, HOME).map(|hunter| hunter.point());
    assert_eq!(point(&[below.clone(), far(50), far(-20)]), Ok(2));
    assert_eq!(point(&[below, far(101)]), Err(Ended::Lost));
    assert_eq!(point(&[]), Err(Ended::Empty));
}

#[test]
fn a_jump_without_an_end_or_a_label_stops() {
    let jump = |name: &str| Step::Jump(name.into());
    let mut world = World::new(vec![walk(0, 0), Step::Label("a".into()), jump("b")]);
    world.run(200);
    assert_eq!(world.hunter.ended(), Some(Ended::NoLabel));
    let mut world = World::new(vec![walk(0, 0), Step::Label("a".into()), jump("a")]);
    world.run(200);
    assert_eq!(world.hunter.ended(), Some(Ended::Empty));
}

#[test]
fn it_stops_to_fight_and_goes_on_after_the_last_one() {
    let mut world = World::new(vec![walk(0, 0), walk(30, 0)]);
    world.hunt.monsters = 2;
    world.run(1_000);
    world.monsters = vec![monster(1, 5, 0)];
    world.run(1_000);
    assert!(!world.hunter.fights(), "one is passed by");
    world.monsters.push(monster(2, 6, 0));
    assert_eq!(world.run(1_000), [Act::Halt]);
    // Until nobody is left, and one that cannot be reached is let go.
    world.monsters.pop();
    world.target = Some(1);
    assert_eq!((world.run(8_000), world.hunter.phase()), (vec![], Phase::Fighting));
    world.monsters[0].life = 50;
    assert_eq!(world.run(9_000), []);
    assert_eq!(world.run(2_000), [Act::LetGo { creature: 1 }]);
    (world.target, world.monsters) = (None, Vec::new());
    assert_eq!(world.run(200), [go(30, 0)]);
    // Without who chooses a target, it would wait for ever.
    (world.has_targets, world.monsters) = (false, vec![monster(1, 9, 0), monster(2, 9, 1)]);
    world.run(200);
    assert!(!world.hunter.fights());
}

#[test]
fn it_goes_to_each_corpse_once() {
    let mut world = World::new(vec![walk(0, 0), walk(30, 0)]);
    assert_eq!(world.run(200), [go(30, 0)]);
    world.corpses = vec![(at(0, 4), 1), (at(3, 0), 1), (at(3, 1), 2)];
    let near = Act::Loot { at: at(3, 0) };
    assert_eq!(world.run(900), [near]);
    // What is around is taken together. One thing did not fit, so its corpse is left.
    world.corpses = vec![(at(0, 4), 1), (at(3, 1), 1)];
    assert_eq!(world.run(1_000), [Act::Loot { at: at(0, 4) }]);
    world.corpses = vec![(at(3, 1), 1)];
    assert_eq!(world.run(300), [go(30, 0)]);
    // Another one falls on the same tile.
    world.corpses = vec![(at(3, 1), 2)];
    assert_eq!(world.run(300), [Act::Loot { at: at(3, 1) }]);
    // Who cannot get there gives it up.
    (world.is_held, world.own) = (true, at(9, 0));
    assert_eq!(world.run(7_000).first(), Some(&go(30, 0)));
    world.hunt.loots = false;
    world.corpses.push((at(9, 1), 1));
    assert!(!world.run(5_000).iter().any(|act| matches!(act, Act::Loot { .. })));
}

#[test]
fn who_is_stuck_attacks_what_is_in_the_way_or_goes_to_the_next_point() {
    let mut world = World::new(vec![walk(0, 0), walk(8, 0), walk(16, 0)]);
    (world.is_held, world.hunt.fights, world.hunt.crosses) = (true, false, true);
    world.monsters = vec![monster(1, 1, 0)];
    world.run(5_000);
    assert!(world.hunter.fights());
    world.monsters.clear();
    let acts = world.run(4_000);
    assert!(acts.contains(&Act::Go { to: at(8, 0), crosses: true }));
    world.run(30_000);
    assert_eq!(world.hunter.ended(), Some(Ended::Stuck));
    let mut world = World::new(vec![walk(0, 0), walk(8, 0), walk(16, 0)]);
    world.is_held = true;
    world.run(7_000);
    world.is_held = false;
    world.run(10_000);
    assert_eq!((world.own, world.hunter.ended()), (at(16, 0), Some(Ended::Finished)));
}

#[test]
fn the_stairs_lead_to_the_next_step() {
    let below = Position { x: 104, y: 101, z: 8 };
    let route = vec![walk(0, 0), Step::Stairs(at(4, 0), Way::East), Step::Label("a".into()), Step::Walk(below)];
    let mut world = World::new(route.clone());
    assert_eq!(world.run(1_400), [go(4, 0), Act::Step(Way::East)]);
    world.own = Position { x: 105, y: 101, z: 8 };
    world.run(1_000);
    assert_eq!((world.own, world.hunter.ended()), (below, Some(Ended::Finished)));
    // They do not work.
    let mut world = World::new(route.clone());
    world.run(6_000);
    assert_eq!(world.hunter.ended(), Some(Ended::Stuck));
    // Someone falls to another floor: the hunt goes on from the point there, or stops.
    let mut world = World::new(route);
    world.own = below;
    world.run(100);
    assert_eq!((world.hunter.point(), world.hunter.ended()), (4, Some(Ended::Finished)));
    world = World::new(vec![walk(0, 0), walk(9, 0)]);
    world.own = below;
    world.run(100);
    assert_eq!(world.hunter.ended(), Some(Ended::Lost));
}

#[test]
fn things_are_used_until_they_work() {
    let above = Position { z: 6, ..at(12, 0) };
    let rope = Step::UseWith { at: at(12, 0), item: 3003 };
    let route = vec![walk(0, 0), Step::Use { at: at(6, 0), item: 1629 }, rope, Step::Walk(above)];
    let used = Act::Use { at: at(6, 0), item: 1629 };
    let mut world = World::new(route.clone());
    let acts = world.run(2_000);
    assert_eq!((acts.first(), acts.last()), (Some(&go(6, 0)), Some(&used)));
    world.goal = Some(at(6, 0));
    let acts = world.run(9_000);
    let rope = Act::UseWith { at: at(12, 0), item: 3003 };
    assert!(acts.iter().filter(|act| **act == rope).count() >= 2, "{acts:?}");
    world.own = above;
    world.run(200);
    assert_eq!(world.hunter.ended(), Some(Ended::Finished));
    // A door that is already open is passed, and without the rope it ends.
    let mut world = World::new(route.clone());
    (world.ready, world.tools) = (Ready::Done, 0);
    assert!(!world.run(9_000).contains(&used));
    assert_eq!(world.hunter.ended(), Some(Ended::NoTool));
    let mut world = World::new(route);
    world.ready = Ready::Missing;
    world.run(9_000);
    assert_eq!(world.hunter.ended(), Some(Ended::Stuck));
}

#[test]
fn the_player_has_the_character_first() {
    let mut world = World::new(vec![walk(0, 0), walk(30, 0)]);
    world.monsters = vec![monster(1, 1, 0)];
    world.is_by_hand = true;
    assert_eq!((world.run(1_000), world.hunter.phase()), (vec![], Phase::Paused));
    assert!(!world.hunter.fights());
    world.is_by_hand = false;
    assert_eq!(world.run(100), [Act::Halt]);
}

#[test]
fn a_route_is_written_while_the_player_walks() {
    let (mut recorder, mut route) = (Recorder::default(), Vec::new());
    let mut now = 0;
    let mut follow = |recorder: &mut Recorder, route: &mut Vec<Step>, to: Position| {
        now += STEP;
        recorder.follow(to, Way::North, now, route);
        now
    };
    // Ten to the east and five to the south: a point after eight, one in the corner that is too near for it, and so on.
    for x in 0..=12 {
        follow(&mut recorder, &mut route, at(x, 0));
    }
    for y in 1..=5 {
        follow(&mut recorder, &mut route, at(12, y));
    }
    assert_eq!(route, [walk(0, 0), walk(8, 0), walk(12, 0)]);
    let now = follow(&mut recorder, &mut route, at(12, 5));
    recorder.used(Step::Use { at: at(13, 5), item: 1629 }, now, &mut route);
    follow(&mut recorder, &mut route, at(13, 5));
    let now = follow(&mut recorder, &mut route, at(14, 5));
    recorder.stepped(Way::SouthEast, now);
    let below = Position { z: 8, ..at(15, 6) };
    follow(&mut recorder, &mut route, below);
    let door = Step::Use { at: at(13, 5), item: 1629 };
    let after = [walk(12, 5), door, walk(13, 5), Step::Stairs(at(14, 5), Way::SouthEast), Step::Walk(below)];
    assert_eq!(route.get(3..).unwrap(), after);
    // A ladder is only the use of it.
    let now = follow(&mut recorder, &mut route, below);
    recorder.used(Step::Use { at: below, item: 1948 }, now, &mut route);
    follow(&mut recorder, &mut route, at(15, 7));
    follow(&mut recorder, &mut route, at(15, 9));
    recorder.end(&mut route);
    assert_eq!(route.get(8..).unwrap(), [Step::Use { at: below, item: 1948 }, walk(15, 7), walk(15, 9)]);
}

#[test]
fn it_stays_while_something_is_done_beside_it_and_says_what_the_route_says() {
    let hello = || "hello".to_owned();
    let mut world = World::new(vec![walk(0, 0), walk(8, 0), Step::Say(hello()), Step::Say(hello())]);
    world.holds = true;
    assert_eq!((world.run(5_000), world.hunter.phase(), world.own), (Vec::new(), Phase::Looting, HOME));
    world.holds = false;
    assert_eq!(world.run(5_000), [go(8, 0), Act::Say(hello()), Act::Say(hello())]);
    assert_eq!(world.hunter.ended(), Some(Ended::Finished));
}
