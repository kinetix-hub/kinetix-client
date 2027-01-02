// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;

use super::hunt::all;
use super::*;

const HOME: Position = Position { x: 100, y: 100, z: 7 };
const TICK: u64 = 250;
const POTION: u16 = 266;
const SWORD: u16 = 3264;
const CHEESE: u16 = 3607;
const BAG: u16 = 2853;
const NPC: u32 = 9;

fn at(x: i32) -> Position {
    HOME.moved(x, 0, 0).unwrap()
}

/// A town with an NPC that does everything, and answers in the next moment.
struct World {
    hunt: Hunt,
    route: Vec<Step>,
    hunter: Hunter,
    own: Position,
    is_safe: bool,
    npc: Option<Position>,
    /// It hears but does nothing.
    is_deaf: bool,
    is_talking: bool,
    answers: u32,
    is_trading: bool,
    wares: Vec<Ware>,
    money: (u64, u64),
    capacity: u32,
    carried: BTreeMap<u16, u32>,
    before: BTreeMap<u16, u32>,
    stash: BTreeMap<u16, u32>,
    /// Which one is open in each window.
    windows: BTreeMap<u8, usize>,
    /// What is in each container. The first one is on the back.
    bags: Vec<Vec<u16>>,
    now: u64,
    acts: Vec<Act>,
}

impl World {
    fn new(route: Vec<Step>) -> Self {
        let ware = |item, asks, pays| Ware { item, fluid: 0, weight: 100, asks, pays, most: 100 };
        let mut hunt = all();
        hunt.supplies.rows[1] = Supply { item: Some(POTION), least: 10, most: 150 };
        Self {
            hunt,
            hunter: Hunter::begin_at(0),
            route,
            own: HOME,
            is_safe: true,
            npc: Some(at(2)),
            is_deaf: false,
            is_talking: false,
            answers: 0,
            is_trading: false,
            wares: vec![ware(POTION, 50, 0), ware(SWORD, 0, 25)],
            money: (0, 100_000),
            capacity: 50_000,
            carried: BTreeMap::from([(POTION, 5), (SWORD, 4), (CHEESE, 7), (BAG, 2)]),
            before: BTreeMap::from([(POTION, 50), (SWORD, 1), (BAG, 2)]),
            stash: BTreeMap::new(),
            windows: BTreeMap::new(),
            bags: vec![vec![POTION, BAG, SWORD, SWORD, BAG], vec![POTION, SWORD], vec![CHEESE, SWORD]],
            now: 0,
            acts: Vec::new(),
        }
    }

    fn amount(&self, item: u16) -> u32 {
        self.carried.get(&item).copied().unwrap_or_default()
    }

    fn obey(&mut self, deed: &Deed) {
        match deed {
            Deed::Greet(NPC) => self.is_talking = true,
            _ if self.is_deaf => self.answers += 1,
            Deed::Greet(_) => panic!("nobody has this number"),
            Deed::Ask(words) => {
                self.answers += 1;
                match words {
                    Words::Trade => self.is_trading = true,
                    Words::Yes if matches!(self.route[self.hunter.point()], Step::Talk { deal: Deal::Bank, .. }) => {
                        self.money = (0, self.money.0 + self.money.1);
                    }
                    Words::Yes
                        if matches!(self.route[self.hunter.point()], Step::Talk { deal: Deal::Withdraw(_), .. }) =>
                    {
                        self.money = (self.money.0 + 300, self.money.1 - 300);
                    }
                    Words::Yes => self.own = at(500),
                    Words::Deposit | Words::Place(_) | Words::Withdraw(_) => {}
                    Words::Free(word) if word == "fly" => self.own = at(500),
                    // Not every word has an answer.
                    Words::Free(_) => self.answers -= 1,
                }
            }
            Deed::Leave => (self.is_talking, self.is_trading) = (false, false),
            Deed::Buy { ware: (item, _), amount } => {
                let price = self.wares.iter().find(|ware| ware.item == *item).unwrap().asks;
                let all = self.money.0 + self.money.1 - u64::from(price * amount);
                self.money = (self.money.0.min(all), all - self.money.0.min(all));
                self.capacity -= amount * 100;
                *self.carried.entry(*item).or_default() += amount;
            }
            Deed::Sell { ware: (item, _), amount } => *self.carried.get_mut(item).unwrap() -= amount,
            Deed::Close(window) => drop(self.windows.remove(window).unwrap()),
            Deed::OpenBack => drop(self.windows.insert(0, 0)),
            Deed::OpenInside { window, slot, item } => {
                let bag = &self.bags[self.windows[window]];
                assert_eq!((bag[usize::from(*slot)], *item), (BAG, BAG));
                let number = bag.iter().take(usize::from(*slot)).filter(|item| **item == BAG).count() + 1;
                let free = (0..).find(|window| !self.windows.contains_key(window)).unwrap();
                assert!(self.windows.insert(free, number).is_none());
            }
            Deed::Stow { window, slot, item, amount } => {
                let bag = self.windows[window];
                assert_eq!(self.bags[bag][usize::from(*slot)], *item);
                let amount = if let Some(amount) = amount {
                    self.bags[bag].remove(usize::from(*slot));
                    u32::from(*amount)
                } else {
                    self.bags.iter_mut().for_each(|bag| bag.retain(|other| other != item));
                    self.amount(*item)
                };
                *self.carried.get_mut(item).unwrap() -= amount;
                *self.stash.entry(*item).or_default() += amount;
            }
        }
    }

    fn run(&mut self, time: u64) -> Vec<Act> {
        let end = self.now + time;
        while self.now < end {
            self.now += TICK;
            let npc = self.npc;
            let mut hunter = std::mem::take(&mut self.hunter);
            let bags = || {
                let things = |bag: usize| {
                    self.bags[bag].iter().map(|item| Inside { item: *item, amount: 1, is_bag: *item == BAG }).collect()
                };
                self.windows.iter().map(|(window, bag)| Bag { window: *window, things: things(*bag) }).collect()
            };
            let loot = || {
                let more = |(item, amount): (&u16, &u32)| {
                    let before = self.before.get(item).copied().unwrap_or_default();
                    (*item, amount.saturating_sub(before))
                };
                self.carried.iter().map(more).collect()
            };
            let town = Town {
                npc: &|name| npc.filter(|_| ["Ana", ""].contains(&name)).map(|at| (NPC, at)),
                partners: if self.is_talking { &[NPC] } else { &[] },
                answers: self.answers,
                shop: self.is_trading.then_some(&self.wares[..]),
                money: self.money,
                capacity: self.capacity,
                loot: &loot,
                has_stash: self.own == HOME,
                bags: &bags,
            };
            let land = Land {
                own: self.own,
                is_by_hand: false,
                is_safe: self.is_safe,
                has_targets: true,
                target: None,
                monsters: &[],
                corpses: &[],
                holds: false,
                ready: &|_| Ready::Yes,
                amount: &|item| self.amount(item),
                town: &town,
            };
            let act = hunter.decide(&self.hunt, &self.route, &land, self.now);
            self.hunter = hunter;
            let Some(act) = act else { continue };
            self.hunter.did(&act, self.own, self.now);
            match &act {
                Act::Go { to, .. } => self.own = *to,
                Act::Town(deed) => self.obey(deed),
                _ => {}
            }
            self.acts.push(act);
        }
        std::mem::take(&mut self.acts)
    }

    fn deeds(&mut self, time: u64) -> Vec<Deed> {
        let acts = self.run(time).into_iter();
        acts.filter_map(|act| if let Act::Town(deed) = act { Some(deed) } else { None }).collect()
    }
}

fn talk(deal: Deal) -> Step {
    Step::Talk { at: HOME, npc: "Ana".into(), deal }
}

#[test]
fn it_goes_to_the_town_only_when_little_is_left() {
    let label = || "hunt".to_owned();
    let route =
        vec![Step::Walk(at(4)), Step::Label(label()), Step::Walk(at(8)), Step::Check(label()), Step::Walk(at(20))];
    let mut world = World::new(route.clone());
    world.hunt.repeats = true;
    world.carried.insert(POTION, 10);
    world.run(10_000);
    assert!(world.own.x <= at(8).x && world.hunter.ended().is_none());
    // So many were used, and nothing of the way there gives more.
    world.carried.insert(POTION, 9);
    let acts = world.run(10_000);
    assert!(acts.contains(&Act::Go { to: at(20), crosses: false }));
    assert_eq!(world.hunter.ended(), Some(Ended::Unsupplied));
    // The same when there is no room for more loot.
    let mut world = World::new(route);
    world.carried.insert(POTION, 10);
    (world.hunt.supplies.minds_capacity, world.hunt.supplies.capacity) = (true, 501);
    assert!(world.run(10_000).contains(&Act::Go { to: at(20), crosses: false }));
}

#[test]
fn a_route_without_a_way_to_the_town_ends_when_little_is_left() {
    let mut world = World::new(vec![Step::Walk(at(4)), Step::Walk(at(8))]);
    world.hunt.repeats = true;
    world.run(2_000);
    assert_eq!(world.hunter.ended(), None, "not where nothing attacks");
    world.is_safe = false;
    world.run(1_000);
    assert_eq!(world.hunter.ended(), Some(Ended::Unsupplied));
}

#[test]
fn it_sells_the_loot_and_buys_what_is_missing() {
    let mut world = World::new(vec![talk(Deal::Sell), talk(Deal::Buy), Step::Wait(60)]);
    let sold = Deed::Sell { ware: (SWORD, 0), amount: 3 };
    let trade = Deed::Ask(Words::Trade);
    let buy = |amount| Deed::Buy { ware: (POTION, 0), amount };
    let hello = || Deed::Greet(NPC);
    // No more than so many in each deal.
    let all = [hello(), trade.clone(), sold, Deed::Leave, hello(), trade, buy(100), buy(45), Deed::Leave];
    assert_eq!(world.deeds(15_000), all);
    assert_eq!((world.amount(POTION), world.amount(SWORD), world.amount(CHEESE)), (150, 1, 7));
    assert_eq!((world.hunter.ended(), world.hunter.phase()), (None, Phase::Waiting));
    // As many as the money pays, if that is enough.
    let mut world = World::new(vec![talk(Deal::Buy), Step::Wait(60)]);
    world.money = (100, 200);
    assert!(world.deeds(5_000).contains(&buy(6)));
    assert_eq!(world.hunter.ended(), None);
    let mut world = World::new(vec![talk(Deal::Buy)]);
    world.money = (0, 220);
    world.run(5_000);
    assert_eq!((world.amount(POTION), world.hunter.ended()), (9, Some(Ended::Unsupplied)));
}

#[test]
fn the_money_goes_to_the_bank_and_the_boat_goes_to_another_town() {
    let sail = || talk(Deal::Travel("Carlin".into()));
    let mut world = World::new(vec![talk(Deal::Bank), sail(), Step::Walk(at(501))]);
    world.money = (500, 5);
    let [deposit, yes] = [Words::Deposit, Words::Yes].map(Deed::Ask);
    let place = Deed::Ask(Words::Place("Carlin".into()));
    let first = [Deed::Greet(NPC), deposit, yes.clone(), Deed::Leave, Deed::Greet(NPC), place, yes];
    assert_eq!(world.deeds(15_000), first);
    assert_eq!((world.money, world.own, world.hunter.ended()), ((0, 505), at(501), Some(Ended::Finished)));
}

#[test]
fn who_does_not_answer_is_given_up() {
    let mut world = World::new(vec![talk(Deal::Buy)]);
    world.npc = None;
    world.run(15_000);
    assert_eq!(world.hunter.ended(), None, "it may come back");
    world.run(10_000);
    assert_eq!(world.hunter.ended(), Some(Ended::NoAnswer));
    for deal in [Deal::Bank, Deal::Sell, Deal::Travel("x".into())] {
        let mut world = World::new(vec![talk(deal)]);
        (world.is_deaf, world.money) = (true, (5, 0));
        world.run(40_000);
        assert_eq!(world.hunter.ended(), Some(Ended::NoAnswer));
    }
}

#[test]
fn the_loot_goes_to_the_stash_from_every_bag() {
    let mut world = World::new(vec![Step::Keep(HOME), Step::Wait(60)]);
    world.windows = BTreeMap::from([(2, 1), (5, 2)]);
    let deeds = world.deeds(15_000);
    assert_eq!(deeds[..3], [Deed::Close(2), Deed::Close(5), Deed::OpenBack]);
    assert_eq!(world.stash, BTreeMap::from([(SWORD, 3), (CHEESE, 7)]));
    assert_eq!(world.bags, [vec![POTION, BAG, BAG], vec![POTION], vec![SWORD]], "the one from before stays");
    // The one on the back is open, and no other.
    assert_eq!((world.windows.clone(), world.amount(POTION)), (BTreeMap::from([(0, 0)]), 5));
    assert_eq!((world.hunter.ended(), world.hunter.phase()), (None, Phase::Waiting));
    // Without loot nothing is touched, and away from the depot it ends.
    let mut world = World::new(vec![Step::Keep(HOME), Step::Wait(60)]);
    world.before = world.carried.clone();
    assert_eq!(world.deeds(5_000), []);
    let mut world = World::new(vec![Step::Keep(at(50))]);
    world.run(10_000);
    assert_eq!(world.hunter.ended(), Some(Ended::NoStash));
}

#[test]
fn money_is_taken_from_the_bank_and_any_words_can_be_said() {
    let words = |words: &str| talk(Deal::Say(words.into()));
    let mut world = World::new(vec![talk(Deal::Withdraw(300)), words("mission, ,yes"), Step::Wait(60)]);
    world.money = (20, 1_000);
    let ask = |words: Words| Deed::Ask(words);
    let free = |word: &str| Deed::Ask(Words::Free(word.into()));
    let hello = || Deed::Greet(NPC);
    let first = [hello(), ask(Words::Withdraw(300)), ask(Words::Yes), Deed::Leave];
    let all = [&first[..], &[hello(), free("mission"), free("yes"), Deed::Leave]].concat();
    assert_eq!(world.deeds(20_000), all);
    assert_eq!((world.money, world.hunter.ended()), ((320, 700), None));
    // A word can take the character to another place.
    let mut world = World::new(vec![words("fly,back"), Step::Walk(at(501))]);
    assert_eq!(world.deeds(10_000), [hello(), free("fly")]);
    assert_eq!((world.own, world.hunter.ended()), (at(501), Some(Ended::Finished)));
    // Without a name it is the nearest one.
    let mut world = World::new(vec![Step::Talk { at: HOME, npc: String::new(), deal: Deal::Bank }]);
    world.money = (5, 0);
    assert!(world.deeds(5_000).contains(&hello()));
}
