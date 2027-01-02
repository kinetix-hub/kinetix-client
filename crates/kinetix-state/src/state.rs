// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::{BTreeMap, BTreeSet};

use kinetix_core::{Direction, Position};
use kinetix_protocol::{
    Blessed, Found, Greeting, Item, LootPlaces, Message, Monk, Order, Place, Player, Skills, SpellChange, SpellPart,
    Standing, Thing as Told, Tile, Unjust,
};

use crate::map::creature_of;
use crate::{Containers, Creatures, Map, Mismatch, Thing, Vips};

/// Things of a tile that are kept. The server counts on it.
const MOST_THINGS: usize = 10;

/// The files of the game, as far as the order of a tile needs them.
pub trait ItemOrder {
    /// Whether creatures walk over it: ground, borders, walls and doors.
    fn is_below_creatures(&self, item: u16) -> bool;
}

impl<F: Fn(u16) -> bool> ItemOrder for F {
    fn is_below_creatures(&self, item: u16) -> bool {
        self(item)
    }
}

/// What the character is under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Conditions {
    /// One bit for each.
    pub marks: u64,
    /// How much of the taint of Bakragore, up to 9.
    pub taint: u8,
    pub rests: bool,
    /// Of a monk: points, and whether it is at peace.
    pub harmony: u8,
    pub is_serene: bool,
    /// The spell of the virtue that it follows.
    pub virtue: Option<u16>,
}

/// The places of the body, from 1. The first of the list is not used.
const PLACES: usize = 11;

/// Everything known about one session.
#[derive(Debug, Default)]
pub struct State {
    greeting: Option<Greeting>,
    map: Map,
    creatures: Creatures,
    player: Player,
    skills: Box<Skills>,
    standing: Standing,
    conditions: Conditions,
    worn: [Option<Item>; PLACES],
    containers: Containers,
    spells: BTreeSet<u16>,
    spell_changes: Vec<SpellChange>,
    /// How many of each type and tier.
    carried: BTreeMap<(u16, u8), u32>,
    loot_places: LootPlaces,
    unjust: Unjust,
    open_fights: u8,
    has_stash_at_hand: bool,
    has_market_at_hand: bool,
    found: Option<Box<Found>>,
    blessed: Blessed,
    /// What is only a number, by its kind.
    resources: BTreeMap<u8, u64>,
    /// Of the account, that can change hands.
    coins: u32,
    transferable_coins: u32,
    world_light: (u8, u8),
    world_time: (u8, u8),
    vips: Vips,
    has_ended: bool,
}

impl State {
    /// What the server said when the player came in.
    pub fn greeting(&self) -> Option<&Greeting> {
        self.greeting.as_ref()
    }

    pub fn map(&self) -> &Map {
        &self.map
    }

    pub fn creatures(&self) -> &Creatures {
        &self.creatures
    }

    pub fn player(&self) -> &Player {
        &self.player
    }

    pub fn skills(&self) -> &Skills {
        &self.skills
    }

    pub fn standing(&self) -> Standing {
        self.standing
    }

    pub fn vips(&self) -> &Vips {
        &self.vips
    }

    /// What the player asked for and the server does not answer.
    pub fn asked(&mut self, order: &Order) {
        if let Order::Vip(request) = order {
            self.vips.asked(request);
        }
    }

    pub fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    /// What is in one of the places of the body.
    pub fn worn(&self, slot: u8) -> Option<&Item> {
        self.worn.get(usize::from(slot))?.as_ref()
    }

    /// Where the player chose that each kind of loot goes.
    pub fn loot_places(&self) -> &LootPlaces {
        &self.loot_places
    }

    /// The kills that were not justified.
    pub fn unjust(&self) -> &Unjust {
        &self.unjust
    }

    /// Whether things can be put in the stash from where the character is.
    pub fn has_stash_at_hand(&self) -> bool {
        self.has_stash_at_hand
    }

    /// Whether the market can be opened from where the character is.
    pub fn has_market_at_hand(&self) -> bool {
        self.has_market_at_hand
    }

    /// What the search in the locker found.
    pub fn found(&self) -> Option<&Found> {
        self.found.as_deref()
    }

    /// Fights with other players that are still open.
    pub fn open_fights(&self) -> u8 {
        self.open_fights
    }

    pub fn blessed(&self) -> Blessed {
        self.blessed
    }

    /// Every coin of the account.
    pub fn coins(&self) -> u32 {
        self.coins
    }

    /// The ones that can change hands.
    pub fn transferable_coins(&self) -> u32 {
        self.transferable_coins
    }

    /// How much there is of something that is only a number.
    pub fn resource(&self, kind: u8) -> u64 {
        self.resources.get(&kind).copied().unwrap_or_default()
    }

    /// Whether the server told it, even if there is none.
    pub fn has_resource(&self, kind: u8) -> bool {
        self.resources.contains_key(&kind)
    }

    pub fn containers(&self) -> &Containers {
        &self.containers
    }

    /// Whether the character learned it.
    pub fn knows(&self, spell: u16) -> bool {
        self.spells.contains(&spell)
    }

    /// How much something of a spell is more, or less, than what the files say.
    pub fn change_of(&self, spell: u16, part: SpellPart) -> i64 {
        let changes = self.spell_changes.iter().filter(|change| change.spell == spell && change.part == part);
        changes.map(|change| i64::from(change.amount)).sum()
    }

    /// Everything that is carried: what it is, its tier and how many.
    pub fn belongings(&self) -> impl Iterator<Item = (u16, u8, u32)> {
        self.carried.iter().map(|((id, tier), amount)| (*id, *tier, *amount))
    }

    /// How many are carried, wherever they are. Without a tier, all of them.
    pub fn carried(&self, id: u16, tier: Option<u8>) -> u32 {
        let (least, most) = tier.map_or((0, u8::MAX), |tier| (tier, tier));
        let found = self.carried.range((id, least)..=(id, most));
        found.fold(0, |sum, (_, amount)| sum.saturating_add(*amount))
    }

    /// Level and color.
    pub fn world_light(&self) -> (u8, u8) {
        self.world_light
    }

    /// Hour and minute.
    pub fn world_time(&self) -> (u8, u8) {
        self.world_time
    }

    pub fn has_ended(&self) -> bool {
        self.has_ended
    }

    /// The creature a message talks about, and where it is.
    pub fn creature_in(&self, place: Place) -> Option<(u32, Position)> {
        let (at, index) = self.find(place).ok()?;
        self.map.things(at).get(usize::from(index)).and_then(|thing| match thing {
            Thing::Creature(id) => Some((*id, at)),
            Thing::Item(_) => None,
        })
    }

    /// Keeps what a message says. Those about something that only happens, like a text or an effect, change nothing.
    pub fn apply(&mut self, message: &Message, order: &impl ItemOrder) -> Result<(), Mismatch> {
        match message {
            Message::Greeting(greeting) => self.greeting = Some(greeting.clone()),
            Message::Map { center, tiles } => {
                self.map.clear();
                self.creatures.all_out_of_sight();
                return self.look(*center, tiles);
            }
            Message::Edge { center, tiles } => return self.look(*center, tiles),
            Message::Tile(tile) => return self.put_tile(tile),
            Message::Added { at, index, thing } => return self.add(*at, (*index).into(), thing),
            Message::Changed { place, thing } => {
                let (at, index) = self.find(*place)?;
                self.take(at, index)?;
                return self.add(at, index.into(), thing);
            }
            Message::Turned { creature, direction, blocks, .. } => {
                let creature = self.creatures.get_mut(*creature)?;
                (creature.direction, creature.blocks) = (*direction, *blocks);
            }
            Message::Removed(place) => {
                let (at, index) = self.find(*place)?;
                self.take(at, index)?;
            }
            Message::Moved { from, to } => return self.walk(*from, *to, order),
            Message::StepRefused(direction) => {
                let own = self.greeting.as_ref().map_or(0, |greeting| greeting.player);
                self.creatures.get_mut(own)?.direction = *direction;
            }
            Message::Creature { id, news } => return self.creatures.change(*id, news),
            Message::Closeness { player, closeness } => self.creatures.get_mut(*player)?.closeness = *closeness,
            Message::WorldLight { level, color } => self.world_light = (*level, *color),
            Message::WorldTime(hour, minute) => self.world_time = (*hour, *minute),
            Message::Player(player) => self.player = *player,
            Message::Skills(skills) => self.skills = skills.clone(),
            Message::Standing(standing) => self.standing = *standing,
            Message::Conditions { marks, taint } => {
                (self.conditions.marks, self.conditions.taint) = (*marks, *taint);
            }
            Message::Rests(rests) => self.conditions.rests = *rests,
            Message::Monk(Monk::Harmony(points)) => self.conditions.harmony = *points,
            Message::Monk(Monk::IsSerene(is_serene)) => self.conditions.is_serene = *is_serene,
            Message::Monk(Monk::Virtue(spell)) => self.conditions.virtue = *spell,
            Message::Worn { slot, item } => {
                // The place of a bag of the shop, which is not on the body, may come as another number.
                if let Some(place) = self.worn.get_mut(usize::from(*slot)) {
                    place.clone_from(item);
                }
            }
            Message::Container(container) => return self.containers.open(container),
            Message::ContainerClosed(window) => self.containers.close(*window),
            Message::Inside { window, change } => return self.containers.change(*window, change),
            Message::Spells(spells) => self.spells = spells.iter().copied().collect(),
            Message::SpellChanges(changes) => self.spell_changes.clone_from(changes),
            Message::Belongings(carried) => {
                self.carried = carried.iter().map(|one| ((one.id, one.tier), one.amount)).collect();
            }
            Message::LootPlaces(places) => self.loot_places.clone_from(places),
            Message::Unjust(unjust) => self.unjust = *unjust,
            Message::Found(found) => self.found = Some(found.clone()),
            Message::Stored(_) | Message::SearchClosed => self.found = None,
            Message::AtHand { stash, market } => (self.has_stash_at_hand, self.has_market_at_hand) = (*stash, *market),
            Message::OpenFights(count) => self.open_fights = *count,
            Message::Blessed(blessed) => self.blessed = *blessed,
            Message::Coins { all, transferable } => (self.coins, self.transferable_coins) = (*all, *transferable),
            Message::Resource { kind, amount } => {
                self.resources.insert(*kind, *amount);
            }
            Message::Vips(news) => self.vips.apply(news),
            Message::Ended(_) => self.has_ended = true,
            Message::InWorld
            | Message::Effects(_)
            | Message::EffectEnded { .. }
            | Message::Ambience(_)
            | Message::Music(_)
            | Message::Heard(_)
            | Message::Speech(_)
            | Message::Text { .. }
            | Message::Amount { .. }
            | Message::Channels(_)
            | Message::ChannelOpened { .. }
            | Message::ChannelClosed(_)
            | Message::ChannelVisit { .. }
            | Message::PrivateOpened(_)
            | Message::MapMark { .. }
            | Message::Atlas(_)
            | Message::Houses(_)
            | Message::Prey(_)
            | Message::Tasks(_)
            | Message::Soulseals(_)
            | Message::Friends(_)
            | Message::Teams(_)
            | Message::Forge(_)
            | Message::Daily(_)
            | Message::Highscores(_)
            | Message::Calendar(_)
            | Message::Proficiency(_)
            | Message::Wheel(_)
            | Message::Shrine(_)
            | Message::ShrineClosed
            | Message::WornImbuements(_)
            | Message::Outcome { .. }
            | Message::Passive(_)
            | Message::Tactics(_)
            | Message::TargetLost
            | Message::SpellWaits { .. }
            | Message::GroupWaits { .. }
            | Message::UseWaits(_)
            | Message::Died { .. }
            | Message::Blessings(_)
            | Message::Hunted(_)
            | Message::Experience { .. }
            | Message::PartyHunt(_)
            | Message::MarketPrices(_)
            | Message::NpcTalk(_)
            | Message::Shop(_)
            | Message::ShopClosed
            | Message::TradeOffer { .. }
            | Message::TradeClosed
            | Message::Stash(_)
            | Message::Goods(_)
            | Message::Paper(_)
            | Message::NameList { .. }
            | Message::GuildMessage(_)
            | Message::Guild(_)
            | Message::Store(_)
            | Message::Beasts(_)
            | Message::Closer { .. }
            | Message::CloserPlayer { .. }
            | Message::Profile(_)
            | Message::Wardrobe(_)
            | Message::CreaturePodium(_)
            | Message::Quests(_)
            | Message::Missions { .. }
            | Message::Followed { .. }
            | Message::FollowedChanged(_)
            | Message::Market { .. }
            | Message::MarketClosed
            | Message::MarketDetails(_)
            | Message::Offers { .. }
            | Message::Later(_) => {}
        }
        Ok(())
    }

    /// Everything is kept even when something does not fit; the first problem is told.
    fn look(&mut self, center: Position, tiles: &[Tile]) -> Result<(), Mismatch> {
        for id in self.map.look_from(center) {
            self.lost_sight_of(id);
        }
        let mut result = Ok(());
        for tile in tiles {
            result = result.and(self.put_tile(tile));
        }
        result
    }

    fn put_tile(&mut self, tile: &Tile) -> Result<(), Mismatch> {
        let things = self.map.things_mut(tile.at).ok_or(Mismatch::OutOfSight(tile.at))?;
        for id in std::mem::take(things).into_iter().filter_map(creature_of) {
            self.lost_sight_of(id);
        }
        let mut result = Ok(());
        for (index, thing) in tile.things.iter().enumerate() {
            result = result.and(self.add(tile.at, index, thing));
        }
        result
    }

    fn lost_sight_of(&mut self, id: u32) {
        if let Ok(creature) = self.creatures.get_mut(id) {
            creature.at = None;
        }
    }

    fn find(&self, place: Place) -> Result<(Position, u8), Mismatch> {
        match place {
            Place::Tile { at, index } => Ok((at, index)),
            Place::Creature(id) => {
                let creature = self.creatures.get(id).ok_or(Mismatch::UnknownCreature(id))?;
                self.index_of(id, creature.at).ok_or(Mismatch::CreatureNotOnMap(id))
            }
        }
    }

    fn index_of(&self, id: u32, at: Option<Position>) -> Option<(Position, u8)> {
        let at = at?;
        let index = self.map.things(at).iter().position(|thing| *thing == Thing::Creature(id))?;
        Some((at, u8::try_from(index).ok()?))
    }

    fn take(&mut self, at: Position, index: u8) -> Result<Thing, Mismatch> {
        let things = self.map.things_mut(at).ok_or(Mismatch::OutOfSight(at))?;
        if usize::from(index) >= things.len() {
            return Err(Mismatch::NoThing { at, index });
        }
        let thing = things.remove(index.into());
        if let Thing::Creature(id) = thing {
            self.lost_sight_of(id);
        }
        Ok(thing)
    }

    fn add(&mut self, at: Position, index: usize, told: &Told) -> Result<(), Mismatch> {
        let (thing, learned) = match told {
            Told::Item(item) => (Thing::Item(item.clone()), Ok(())),
            Told::Creature(creature) => {
                if let Some((_, _, gone)) = creature.new
                    && gone != creature.id
                {
                    self.forget(gone);
                }
                let learned = self.creatures.learn(creature);
                if self.creatures.get(creature.id).is_none() {
                    return learned;
                }
                (Thing::Creature(creature.id), learned)
            }
        };
        let put = self.put(at, index, thing);
        learned.and(put)
    }

    fn put(&mut self, at: Position, index: usize, thing: Thing) -> Result<(), Mismatch> {
        if !self.map.sees(at) {
            return Err(Mismatch::OutOfSight(at));
        }
        let mut result = Ok(());
        if let Thing::Creature(id) = thing {
            let before = self.creatures.get(id).and_then(|creature| creature.at);
            if let Some((before, index)) = self.index_of(id, before) {
                self.take(before, index)?;
                result = Err(Mismatch::TwoPlaces(id));
            }
            self.creatures.get_mut(id)?.at = Some(at);
        }
        let things = self.map.things_mut(at).ok_or(Mismatch::OutOfSight(at))?;
        things.insert(index.min(things.len()), thing);
        // What does not fit is told again when there is room.
        if things.len() > MOST_THINGS
            && let Some(Thing::Creature(id)) = things.pop()
        {
            self.lost_sight_of(id);
        }
        result
    }

    fn forget(&mut self, id: u32) {
        let at = self.creatures.forget(id).and_then(|creature| creature.at);
        if let Some((at, index)) = self.index_of(id, at) {
            // The tile was just seen to have it.
            let _ = self.take(at, index);
        }
    }

    fn walk(&mut self, from: Place, to: Position, order: &impl ItemOrder) -> Result<(), Mismatch> {
        let (at, index) = self.find(from)?;
        let Some(Thing::Creature(id)) = self.map.things(at).get(usize::from(index)) else {
            return Err(Mismatch::NotACreature { at, index });
        };
        let id = *id;
        self.take(at, index)?;
        // After the creatures that are there, under the items that can be picked up.
        let is_loose = |thing: &Thing| matches!(thing, Thing::Item(item) if !order.is_below_creatures(item.id));
        let things = self.map.things(to);
        let index = things.iter().position(is_loose).unwrap_or(things.len());
        self.put(to, index, Thing::Creature(id))?;
        let direction = match (at.x.cmp(&to.x), at.y.cmp(&to.y)) {
            // Who walks diagonally looks to the side.
            (std::cmp::Ordering::Less, _) => Direction::East,
            (std::cmp::Ordering::Greater, _) => Direction::West,
            (_, std::cmp::Ordering::Greater) => Direction::North,
            (_, std::cmp::Ordering::Less) => Direction::South,
            _ => return Ok(()),
        };
        self.creatures.get_mut(id)?.direction = direction;
        Ok(())
    }
}
