// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is done in the town: the bank, the shops, the boats and the stash. One thing is asked for at a time, and the
//! next one waits for what it changed.

use kinetix_core::Position;

use crate::areas::distance;
use crate::hunt::{Ended, Land};
use crate::supplies::Supplies;

/// How long an answer can take, and how many times it is asked again.
const ANSWER: u64 = 4_000;
const TRIES: u32 = 3;
/// Who walks around comes back.
const AWAY: u64 = 20_000;
/// An NPC may say more than one thing, and would not hear what is said at once.
const PAUSE: u64 = 700;
/// After a word that nobody answers.
const QUIET: u64 = 2_500;
/// Less than what the server asks for, because the NPC also walks.
const NEAR: i32 = 3;
/// Farther than this it was taken to another place.
const FAR: i32 = 10;
/// Bags inside of others.
const DEEPEST: usize = 8;

/// What is wanted from an NPC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deal {
    /// Puts all the money in the bank.
    Bank,
    /// Sells the loot that it buys.
    Sell,
    Buy,
    /// Goes to this place with it.
    Travel(String),
    /// Takes this much money from the bank.
    Withdraw(u32),
    /// Says these words, one after the other, separated by commas.
    Say(String),
}

/// What an NPC trades for gold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ware {
    pub item: u16,
    pub fluid: u8,
    /// In hundredths of an ounce.
    pub weight: u32,
    /// Zero when it is not sold, or not bought.
    pub asks: u32,
    pub pays: u32,
    /// In one deal.
    pub most: u32,
}

/// A container that is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bag {
    pub window: u8,
    /// In their order.
    pub things: Vec<Inside>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inside {
    pub item: u16,
    pub amount: u8,
    /// Another container.
    pub is_bag: bool,
}

/// What is around the character in a town.
pub struct Town<'a> {
    /// Who has this name and is seen.
    pub npc: &'a dyn Fn(&str) -> Option<(u32, Position)>,
    /// Who the character talks to.
    pub partners: &'a [u32],
    /// How many times an NPC said something.
    pub answers: u32,
    pub shop: Option<&'a [Ware]>,
    /// In the purse and in the bank.
    pub money: (u64, u64),
    /// In hundredths of an ounce.
    pub capacity: u32,
    /// What the character has more than when the hunt began, without the money.
    pub loot: &'a dyn Fn() -> Vec<(u16, u32)>,
    pub has_stash: bool,
    pub bags: &'a dyn Fn() -> Vec<Bag>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Words {
    Deposit,
    Trade,
    Yes,
    Place(String),
    Withdraw(u32),
    Free(String),
}

/// Something that the character does in the town.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deed {
    Greet(u32),
    Ask(Words),
    Leave,
    Buy {
        ware: (u16, u8),
        amount: u32,
    },
    Sell {
        ware: (u16, u8),
        amount: u32,
    },
    Close(u8),
    /// What is worn on the back.
    OpenBack,
    OpenInside {
        window: u8,
        slot: u8,
        item: u16,
    },
    /// So many of this pile, or without a number all of this kind that the character has.
    Stow {
        window: u8,
        slot: u8,
        item: u16,
        amount: Option<u8>,
    },
}

/// What comes after looking at it.
pub(crate) enum After {
    Do(Deed),
    Wait,
    Done,
    Fail(Ended),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Stage {
    #[default]
    Begin,
    Greeted,
    Talking,
    Asked(Words),
    Trading,
    Left,
    // At the stash.
    Closing,
    Opening,
    Looking,
}

/// Something that was asked for, and how many of the thing there were.
#[derive(Debug, Clone, Copy)]
struct Pending {
    item: u16,
    before: u32,
}

/// Where it is in one of these steps.
#[derive(Debug, Default)]
pub(crate) struct Errand {
    stage: Stage,
    /// When the last thing was asked for, or when it began to wait.
    since: Option<u64>,
    tries: u32,
    answers: u32,
    from: Position,
    /// What was in the purse, and how many words were said.
    purse: u64,
    said: usize,
    /// The last thing, once it left.
    pending: Option<Pending>,
    asks: Option<Pending>,
    /// What the server did not do.
    refused: Vec<u16>,
    /// The containers on the way to the one that is looked at, and how many of the ones inside were seen.
    path: Vec<(u8, usize)>,
    is_opening: bool,
}

impl Errand {
    /// It really left.
    pub fn did(&mut self, deed: &Deed, now: u64) {
        self.since = Some(now);
        match deed {
            Deed::Greet(_) => self.stage = Stage::Greeted,
            Deed::Ask(words) => self.stage = Stage::Asked(words.clone()),
            Deed::Leave => self.stage = Stage::Left,
            Deed::OpenBack => self.stage = Stage::Opening,
            Deed::OpenInside { .. } => {
                self.is_opening = true;
                if let Some((_, seen)) = self.path.last_mut() {
                    *seen += 1;
                }
            }
            Deed::Buy { .. } | Deed::Sell { .. } | Deed::Stow { .. } => self.pending = self.asks.take(),
            Deed::Close(_) => {}
        }
    }

    fn has_waited(&self, time: u64, now: u64) -> bool {
        self.since.is_none_or(|since| now >= since + time)
    }

    /// Begins to talk again, or gives up.
    fn again(&mut self) -> After {
        self.tries += 1;
        if self.tries >= TRIES {
            return After::Fail(Ended::NoAnswer);
        }
        (self.stage, self.since, self.pending, self.said) = (Stage::Begin, None, None, 0);
        After::Wait
    }

    /// The boat left with the character.
    pub fn has_travelled(&self, own: Position) -> bool {
        matches!(self.stage, Stage::Asked(Words::Yes | Words::Free(_)))
            && (own.z != self.from.z || distance(own, self.from) > FAR)
    }

    pub fn is_near(name: &str, land: &Land<'_>) -> bool {
        (land.town.npc)(name).is_some_and(|(_, at)| at.z == land.own.z && distance(at, land.own) <= NEAR)
    }

    pub fn talk(&mut self, name: &str, deal: &Deal, supplies: &Supplies, land: &Land<'_>, now: u64) -> After {
        let town = land.town;
        let npc = (town.npc)(name).map(|(id, _)| id);
        let is_talking = npc.is_some_and(|npc| town.partners.contains(&npc));
        match &self.stage {
            Stage::Begin => match npc.filter(|_| Self::is_near(name, land)) {
                Some(_) if is_talking => {
                    (self.stage, self.since) = (Stage::Talking, None);
                    After::Wait
                }
                Some(npc) => After::Do(Deed::Greet(npc)),
                None if now >= *self.since.get_or_insert(now) + AWAY => After::Fail(Ended::NoAnswer),
                None => After::Wait,
            },
            Stage::Greeted if is_talking && self.has_waited(PAUSE, now) => {
                self.stage = Stage::Talking;
                self.ask_first(deal, land)
            }
            Stage::Talking => self.ask_first(deal, land),
            Stage::Asked(Words::Trade) if town.shop.is_some() => {
                self.stage = Stage::Trading;
                After::Wait
            }
            // Only the boat answers yes with a journey, which is looked at before the step.
            Stage::Asked(Words::Yes) if *deal == Deal::Bank && town.money.0 == 0 => After::Do(Deed::Leave),
            Stage::Asked(Words::Yes) if matches!(deal, Deal::Withdraw(_)) && town.money.0 > self.purse => {
                After::Do(Deed::Leave)
            }
            // Not every word has an answer.
            Stage::Asked(Words::Free(_))
                if self.has_waited(PAUSE, now) && (town.answers != self.answers || self.has_waited(QUIET, now)) =>
            {
                self.said += 1;
                self.say(deal, land)
            }
            Stage::Asked(Words::Deposit | Words::Place(_) | Words::Withdraw(_))
                if town.answers != self.answers && self.has_waited(PAUSE, now) =>
            {
                self.from = land.own;
                After::Do(Deed::Ask(Words::Yes))
            }
            Stage::Trading => match town.shop {
                Some(wares) => self.trade(*deal == Deal::Buy, wares, supplies, land, now),
                None => self.again(),
            },
            Stage::Left => After::Done,
            _ if self.has_waited(ANSWER, now) => self.again(),
            _ => After::Wait,
        }
    }

    fn ask_first(&mut self, deal: &Deal, land: &Land<'_>) -> After {
        let town = land.town;
        (self.answers, self.purse) = (town.answers, town.money.0);
        match deal {
            Deal::Bank if town.money.0 == 0 => After::Do(Deed::Leave),
            Deal::Bank => After::Do(Deed::Ask(Words::Deposit)),
            Deal::Travel(place) => After::Do(Deed::Ask(Words::Place(place.clone()))),
            Deal::Withdraw(amount) => After::Do(Deed::Ask(Words::Withdraw(*amount))),
            Deal::Say(_) => self.say(deal, land),
            Deal::Sell | Deal::Buy if town.shop.is_some() => {
                self.stage = Stage::Trading;
                After::Wait
            }
            Deal::Sell | Deal::Buy => After::Do(Deed::Ask(Words::Trade)),
        }
    }

    /// The next of the words, or the end of the talk.
    fn say(&mut self, deal: &Deal, land: &Land<'_>) -> After {
        let Deal::Say(text) = deal else { return After::Done };
        let mut words = text.split(',').map(str::trim).filter(|word| !word.is_empty());
        let Some(word) = words.nth(self.said) else { return After::Do(Deed::Leave) };
        (self.answers, self.from) = (land.town.answers, land.own);
        After::Do(Deed::Ask(Words::Free(word.to_owned())))
    }

    /// Whether the last thing that was asked for is still on its way. What did not change is not asked for again.
    fn is_pending(&mut self, land: &Land<'_>, now: u64) -> bool {
        let Some(Pending { item, before }) = self.pending else { return false };
        if (land.amount)(item) == before {
            if !self.has_waited(ANSWER, now) {
                return true;
            }
            self.refused.push(item);
        }
        self.pending = None;
        false
    }

    fn trade(&mut self, buys: bool, wares: &[Ware], supplies: &Supplies, land: &Land<'_>, now: u64) -> After {
        if self.is_pending(land, now) {
            return After::Wait;
        }
        let deed = if buys { self.buy(wares, supplies, land) } else { self.sell(wares, supplies, land) };
        if let Some((deed, item)) = deed {
            self.asks = Some(Pending { item, before: (land.amount)(item) });
            return After::Do(deed);
        }
        let is_sold = |item: u16| wares.iter().any(|ware| ware.item == item && ware.asks > 0);
        // What it does not sell may be sold by the next one.
        let mut short = supplies.chosen().filter(|(item, row)| is_sold(*item) && (land.amount)(*item) < row.least);
        if buys && short.next().is_some() {
            return After::Fail(Ended::Unsupplied);
        }
        After::Do(Deed::Leave)
    }

    fn buy(&self, wares: &[Ware], supplies: &Supplies, land: &Land<'_>) -> Option<(Deed, u16)> {
        let Town { money, capacity, .. } = land.town;
        let money = money.0.saturating_add(money.1);
        supplies.chosen().filter(|(item, _)| !self.refused.contains(item)).find_map(|(item, row)| {
            let ware = wares.iter().find(|ware| ware.item == item && ware.asks > 0)?;
            let paid = u32::try_from(money / u64::from(ware.asks)).unwrap_or(u32::MAX);
            let carried = capacity.checked_div(ware.weight).unwrap_or(u32::MAX);
            let wanted = row.most.max(row.least).saturating_sub((land.amount)(item));
            let amount = wanted.min(paid).min(carried).min(ware.most);
            (amount > 0).then_some((Deed::Buy { ware: (item, ware.fluid), amount }, item))
        })
    }

    /// Nothing that the character already had, and no supplies.
    fn sell(&self, wares: &[Ware], supplies: &Supplies, land: &Land<'_>) -> Option<(Deed, u16)> {
        self.loot(supplies, land).into_iter().find_map(|(item, amount)| {
            let ware = wares.iter().find(|ware| ware.item == item && ware.pays > 0)?;
            Some((Deed::Sell { ware: (item, ware.fluid), amount: amount.min(ware.most) }, item))
        })
    }

    fn loot(&self, supplies: &Supplies, land: &Land<'_>) -> Vec<(u16, u32)> {
        let mut loot = (land.town.loot)();
        loot.retain(|(item, amount)| *amount > 0 && !supplies.has(*item) && !self.refused.contains(item));
        loot
    }

    /// Opens what is carried, one container after the other, and stows each kind of loot that is found. What was open
    /// is closed first: nothing says which of the windows are of the locker.
    pub fn stow(&mut self, supplies: &Supplies, land: &Land<'_>, now: u64) -> After {
        let town = land.town;
        if !town.has_stash {
            let is_late = now >= *self.since.get_or_insert(now) + ANSWER;
            return if is_late { After::Fail(Ended::NoStash) } else { After::Wait };
        }
        let is_over = self.loot(supplies, land).is_empty();
        let bags = (town.bags)();
        match self.stage {
            Stage::Begin if is_over => After::Done,
            Stage::Begin => {
                (self.stage, self.since) = (Stage::Closing, None);
                After::Wait
            }
            Stage::Closing => match bags.first() {
                Some(bag) => After::Do(Deed::Close(bag.window)),
                None => After::Do(Deed::OpenBack),
            },
            Stage::Opening => match bags.first() {
                Some(bag) => {
                    (self.stage, self.path) = (Stage::Looking, vec![(bag.window, 0)]);
                    After::Wait
                }
                // Who has nothing on the back has no loot there.
                None if self.has_waited(ANSWER, now) => After::Done,
                None => After::Wait,
            },
            _ => self.look(is_over, &bags, supplies, land, now),
        }
    }

    fn look(&mut self, is_over: bool, bags: &[Bag], supplies: &Supplies, land: &Land<'_>, now: u64) -> After {
        if self.is_pending(land, now) {
            return After::Wait;
        }
        let new = bags.iter().find(|bag| self.path.iter().all(|(window, _)| *window != bag.window));
        match new {
            Some(bag) if std::mem::take(&mut self.is_opening) => self.path.push((bag.window, 0)),
            // One that was not opened yet, or that is still closing.
            new if (new.is_some() || self.is_opening) && !self.has_waited(ANSWER, now) => return After::Wait,
            _ => self.is_opening = false,
        }
        let depth = self.path.len();
        let Some((window, seen)) = self.path.last().copied() else { return After::Done };
        let bag = bags.iter().find(|bag| bag.window == window);
        if let Some(bag) = bag.filter(|_| !is_over) {
            let things = (0_u8..).zip(&bag.things);
            let inside = things.clone().filter(|(_, thing)| thing.is_bag).nth(seen).filter(|_| depth < DEEPEST);
            let loot = self.loot(supplies, land);
            let found = things.clone().find_map(|(slot, thing)| {
                let (_, amount) = loot.iter().find(|(item, _)| *item == thing.item)?;
                Some((slot, thing, *amount))
            });
            if let Some((slot, &Inside { item, amount, .. }, loot)) = found {
                let before = (land.amount)(item);
                self.asks = Some(Pending { item, before });
                // What the character already had stays.
                let amount = (loot < before).then(|| u8::try_from(loot).unwrap_or(u8::MAX).min(amount.max(1)));
                return After::Do(Deed::Stow { window, slot, item, amount });
            }
            if let Some((slot, thing)) = inside {
                return After::Do(Deed::OpenInside { window, slot, item: thing.item });
            }
        }
        // The one on the back stays open.
        if depth <= 1 {
            return After::Done;
        }
        self.path.pop();
        bag.map_or(After::Wait, |_| After::Do(Deed::Close(window)))
    }
}
