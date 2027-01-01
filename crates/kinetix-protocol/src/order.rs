// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::{Direction, Position, Way};

use crate::bytes::Output;
use crate::message::Tactics;
use crate::session::LEAVE;

/// How far something said in the open is heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Voice {
    #[default]
    Say,
    Whisper,
    Yell,
}

/// Where a spell goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Aim {
    /// Where the character looks, or wherever the spell goes by itself.
    #[default]
    Ahead,
    /// Chosen with the crosshair.
    Chosen(Position),
    /// Where the pointer was.
    Pointed(Position),
    /// Who is attacked.
    Target,
    Own,
}

impl Aim {
    fn write(self, out: Output) -> Output {
        let to = |out: Output, at: Position| out.u16(at.x).u16(at.y).u8(at.z);
        match self {
            Self::Ahead => out.u8(0),
            Self::Chosen(at) => to(out.u8(1), at),
            Self::Pointed(at) => to(out.u8(2), at),
            Self::Target => out.u8(3),
            Self::Own => out.u8(4),
        }
    }
}

/// Where a thing is, or goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// The index is not used by where something goes to.
    Tile { at: Position, index: u8 },
    /// One of the places of the body. Zero is the one where it fits.
    Worn(u8),
    /// In a container that is open.
    Inside { container: u8, slot: u8 },
}

/// A thing, as the client points to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub spot: Spot,
    /// Of the item, or `CREATURE`.
    pub id: u16,
}

/// The number of every creature, when it is pointed to as a thing of a tile.
pub const CREATURE: u16 = 0x63;
/// In the place of a coordinate, what is not on the map.
const NOT_ON_MAP: u16 = 0xFFFF;
const CONTAINER: u16 = 0x40;

impl Spot {
    fn write(self, out: Output) -> Output {
        match self {
            Self::Tile { at, .. } => out.u16(at.x).u16(at.y).u8(at.z),
            Self::Worn(slot) => out.u16(NOT_ON_MAP).u16(slot.into()).u8(0),
            Self::Inside { container, slot } => out.u16(NOT_ON_MAP).u16(CONTAINER | u16::from(container)).u8(slot),
        }
    }

    fn index(self) -> u8 {
        match self {
            Self::Tile { index, .. } => index,
            Self::Worn(_) => 0,
            Self::Inside { slot, .. } => slot,
        }
    }
}

impl Target {
    fn write(self, out: Output) -> Output {
        self.spot.write(out).u16(self.id).u8(self.spot.index())
    }
}

/// When a container is used for a kind of loot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LootSide {
    /// To keep what is looted.
    Loot,
    /// To receive what is taken from the stash.
    Obtain,
}

/// Something the player wants the character to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// One step. It takes the place of the one that the server had not begun.
    Step(Way),
    /// Steps one after the other, which the server takes by itself. They take the place of any other.
    Path(Vec<Way>),
    /// Gives up the steps that did not begin.
    StopWalking,
    Turn(Direction),
    /// Whether the character turns to where it cannot walk.
    TurnWhenBlocked(bool),
    /// Whether every player can look closely at the character.
    LetEveryoneInspect(bool),
    Say(Voice, String),
    /// Says the words of a spell.
    Cast {
        words: String,
        aim: Aim,
    },
    SayTo {
        name: String,
        text: String,
    },
    SayIn {
        channel: u16,
        text: String,
    },
    /// Asks which channels can be opened.
    AskChannels,
    OpenChannel(u16),
    CloseChannel(u16),
    /// Asks whether someone exists, to talk in private.
    OpenPrivate(String),
    Look(Target),
    /// Looks at someone who may not be on the screen.
    LookAt(u32),
    /// Says hello to who has something to say.
    Greet(u32),
    SayToNpcs(String),
    /// Ends every talk with them.
    LeaveNpcs,
    /// Something of a shop, by its number and what it is full of.
    LookInShop(u16, u8),
    Buy {
        ware: (u16, u8),
        amount: u16,
        ignores_capacity: bool,
        in_bags: bool,
    },
    Sell {
        ware: (u16, u8),
        amount: u16,
        keeps_worn: bool,
    },
    CloseShop,
    /// Uses it, or opens it. A container opens in this window.
    Use {
        what: Target,
        window: u8,
    },
    /// Wears it, or takes it off when it is worn. The tier is only told for what can have one.
    Equip {
        id: u16,
        tier: Option<u8>,
    },
    UseWith(Target, Target),
    UseOn {
        what: Target,
        creature: u32,
    },
    Move {
        what: Target,
        to: Spot,
        amount: u8,
    },
    CloseContainer(u8),
    /// Shows, in the same window, the container that this one is in.
    OpenParent(u8),
    /// Shows the page that begins at this thing. Only what has filters uses the last one.
    TurnPage {
        window: u8,
        first: u16,
        filter: u8,
    },
    /// By name, weight, time left or amount, and each one also backwards: from 0 to 7.
    Sort {
        window: u8,
        by: u8,
        containers_first: bool,
        nested: bool,
    },
    /// Sends what is inside to the containers that the player chose for each kind of thing.
    Distribute {
        window: u8,
        nested: bool,
    },
    /// Takes what a corpse has, or one thing of an open one, to where the player chose. The character goes there first.
    Loot {
        what: Target,
        /// Also every other corpse on the tile and around it.
        with_others: bool,
    },
    /// The corpses around the character.
    LootNearby,
    /// Takes everything out of a chest with rewards.
    CollectReward(Target),
    /// Says where a kind of loot goes, or with `None` that it has no place.
    KeepLootIn {
        kind: u8,
        side: LootSide,
        container: Option<Target>,
    },
    OpenLootPlace {
        kind: u8,
        side: LootSide,
    },
    /// Whether what has no place goes to the main container.
    KeepLootInMain(bool),
    /// The things that are left behind, or with `accepts` the only ones that are taken.
    LootList {
        accepts: bool,
        things: Vec<u16>,
    },
    /// Zero for nobody. The other number counts how many times it was asked.
    Attack {
        creature: u32,
        count: u32,
    },
    Follow {
        creature: u32,
        count: u32,
    },
    Tactics(Tactics),
    InviteToParty(u32),
    /// The one of who invited the player.
    JoinParty(u32),
    RevokeInvitation(u32),
    PassLeadership(u32),
    LeaveParty,
    /// Whether the members share the experience.
    ShareExperience(bool),
    /// Takes the side of this one in a fight between players.
    JoinFight(u32),
    /// Begins the hunt of the party again.
    ResetPartyHunt,
    /// Whether the prices of the leader count in the hunt of the party, and not the ones of the market.
    PriceByLeader(bool),
    /// What things are worth to the leader of a party.
    TellPrices(Vec<(u16, u64)>),
    /// Asks for everything about the blessings.
    AskBlessings,
    /// Turns something, such as a chair.
    Rotate(Target),
    /// Packs a piece of furniture, or takes it out of its pack.
    Pack(Target),
    /// Stops attacking, following and walking.
    Stop,
    Leave,
    /// Goes back after a death, once the player read about it.
    ComeBack,
}

/// More than any path has.
const MOST_STEPS: usize = 127;

/// More things than a list of loot can have.
pub const MOST_IN_LOOT_LIST: usize = 2000;

/// More prices would not fit in the longest message that the server takes, which is of eight kilobytes.
pub const MOST_PRICES: usize = 800;

/// The steps of a path have other numbers: from the east, against the clock.
fn step(way: Way) -> u8 {
    match way {
        Way::East => 1,
        Way::NorthEast => 2,
        Way::North => 3,
        Way::NorthWest => 4,
        Way::West => 5,
        Way::SouthWest => 6,
        Way::South => 7,
        Way::SouthEast => 8,
    }
}

impl Order {
    /// The message for the server.
    pub fn write(&self) -> Vec<u8> {
        let code = |code| Output::default().u8(code);
        // Only spells are aimed.
        let unaimed = |message: Output| message.u8(0);
        match self {
            Self::Step(Way::North) => code(0x65),
            Self::Step(Way::East) => code(0x66),
            Self::Step(Way::South) => code(0x67),
            Self::Step(Way::West) => code(0x68),
            Self::StopWalking => code(0x69),
            Self::Path(steps) => {
                let steps = steps.get(..MOST_STEPS).unwrap_or(steps);
                steps.iter().fold(code(0x64).u8(steps.len() as u8), |out, way| out.u8(step(*way)))
            }
            Self::Step(Way::NorthEast) => code(0x6A),
            Self::Step(Way::SouthEast) => code(0x6B),
            Self::Step(Way::SouthWest) => code(0x6C),
            Self::Step(Way::NorthWest) => code(0x6D),
            Self::Turn(Direction::North) => code(0x6F),
            Self::Turn(Direction::East) => code(0x70),
            Self::Turn(Direction::South) => code(0x71),
            Self::Turn(Direction::West) => code(0x72),
            Self::TurnWhenBlocked(turns) => code(0x2E).u8(0).u8((*turns).into()),
            Self::LetEveryoneInspect(lets) => code(0xCE).u8(if *lets { 6 } else { 7 }),
            Self::Say(voice, text) => {
                let mode = match voice {
                    Voice::Say => 1,
                    Voice::Whisper => 2,
                    Voice::Yell => 3,
                };
                unaimed(code(0x96).u8(mode).text(text))
            }
            Self::Cast { words, aim } => aim.write(code(0x96).u8(1).text(words)),
            Self::SayTo { name, text } => unaimed(code(0x96).u8(5).text(name).text(text)),
            Self::SayIn { channel, text } => unaimed(code(0x96).u8(7).u16(*channel).text(text)),
            Self::AskChannels => code(0x97),
            Self::OpenChannel(channel) => code(0x98).u16(*channel),
            Self::CloseChannel(channel) => code(0x99).u16(*channel),
            Self::OpenPrivate(name) => code(0x9A).text(name),
            Self::LookAt(creature) => code(0x8D).u32(*creature),
            Self::Greet(creature) => code(0xEE).u32(*creature),
            Self::SayToNpcs(text) => unaimed(code(0x96).u8(12).text(text)),
            Self::LeaveNpcs => code(0x9E),
            Self::LookInShop(item, fluid) => code(0x79).u16(*item).u8(*fluid),
            Self::Buy { ware: (item, fluid), amount, ignores_capacity, in_bags } => {
                let out = code(0x7A).u16(*item).u8(*fluid).u16(*amount);
                out.u8((*ignores_capacity).into()).u8((*in_bags).into())
            }
            Self::Sell { ware: (item, fluid), amount, keeps_worn } => {
                code(0x7B).u16(*item).u8(*fluid).u16(*amount).u8((*keeps_worn).into())
            }
            Self::CloseShop => code(0x7C),
            Self::Look(what) => what.write(code(0x8C)),
            Self::Use { what, window } => what.write(code(0x82)).u8(*window),
            Self::Equip { id, tier: None } => code(0x77).u16(*id),
            Self::Equip { id, tier: Some(tier) } => code(0x77).u16(*id).u8(*tier),
            Self::UseWith(what, on) => on.write(what.write(code(0x83))),
            Self::UseOn { what, creature } => what.write(code(0x84)).u32(*creature),
            // The last one keeps the slot that was chosen in a container that is sorted, which is not used yet.
            Self::Move { what, to, amount } => to.write(what.write(code(0x78))).u8(*amount).u8(0),
            Self::CloseContainer(window) => code(0x87).u8(*window),
            Self::OpenParent(window) => code(0x88).u8(*window),
            Self::TurnPage { window, first, filter } => code(0xCC).u8(*window).u16(*first).u8(*filter),
            Self::Sort { window, by, containers_first, nested } => {
                code(0x75).u8(*window).u8(0).u8(*by).u8((*containers_first).into()).u8((*nested).into())
            }
            Self::Distribute { window, nested } => code(0x75).u8(*window).u8(1).u8((*nested).into()),
            Self::Loot { what, with_others } => what.write(code(0x8F).u8((*with_others).into())),
            Self::LootNearby => code(0x8F).u8(2),
            Self::CollectReward(what) => what.write(code(0xFF)),
            Self::KeepLootIn { kind, side, container } => {
                let first = match side {
                    LootSide::Loot => 0,
                    LootSide::Obtain => 4,
                };
                match container {
                    Some(container) => container.write(code(0x90).u8(first).u8(*kind)),
                    None => code(0x90).u8(first + 1).u8(*kind),
                }
            }
            Self::OpenLootPlace { kind, side: LootSide::Loot } => code(0x90).u8(2).u8(*kind),
            Self::OpenLootPlace { kind, side: LootSide::Obtain } => code(0x90).u8(6).u8(*kind),
            Self::KeepLootInMain(uses_main) => code(0x90).u8(3).u8((*uses_main).into()),
            Self::LootList { accepts, things } => {
                let things = things.get(..MOST_IN_LOOT_LIST).unwrap_or(things);
                let out = code(0x91).u8((*accepts).into()).u16(things.len() as u16);
                things.iter().fold(out, |out, thing| out.u16(*thing))
            }
            Self::Attack { creature, count } => code(0xA1).u32(*creature).u32(*count),
            Self::Follow { creature, count } => code(0xA2).u32(*creature).u32(*count),
            Self::Tactics(Tactics { chases, is_secure, pvp }) => {
                code(0xA0).u8((*chases).into()).u8((*is_secure).into()).u8(*pvp)
            }
            Self::InviteToParty(player) => code(0xA3).u32(*player),
            Self::JoinParty(leader) => code(0xA4).u32(*leader),
            Self::RevokeInvitation(player) => code(0xA5).u32(*player),
            Self::PassLeadership(player) => code(0xA6).u32(*player),
            Self::LeaveParty => code(0xA7),
            Self::ShareExperience(shares) => code(0xA8).u8((*shares).into()),
            Self::JoinFight(player) => code(0x8E).u32(*player),
            Self::ResetPartyHunt => code(0x2B).u8(0),
            Self::PriceByLeader(is_by_leader) => code(0x2B).u8(1).u8((*is_by_leader).into()),
            Self::TellPrices(prices) => {
                let prices = prices.get(..MOST_PRICES).unwrap_or(prices);
                let out = code(0x2B).u8(2).u16(prices.len() as u16);
                prices.iter().fold(out, |out, (item, price)| out.u16(*item).bytes(&price.to_le_bytes()))
            }
            Self::AskBlessings => code(0xCF),
            Self::Rotate(what) => what.write(code(0x85)),
            Self::Pack(what) => what.write(code(0x8B)),
            Self::Stop => code(0xBE),
            Self::Leave => code(LEAVE),
            Self::ComeBack => code(0x0F),
        }
        .done()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_order_has_its_code() {
        let steps: Vec<u8> = Way::ALL.into_iter().flat_map(|way| Order::Step(way).write()).collect();
        assert_eq!(steps, [0x65, 0x66, 0x67, 0x68, 0x6A, 0x6B, 0x6C, 0x6D]);
        assert_eq!(Order::Path(Way::ALL.to_vec()).write(), [0x64, 8, 3, 1, 7, 5, 2, 8, 6, 4]);
        assert_eq!(Order::Path(vec![Way::East; 500]).write().len(), 2 + MOST_STEPS);
        let others = [
            Order::StopWalking,
            Order::Turn(Direction::West),
            Order::AskChannels,
            Order::AskBlessings,
            Order::Leave,
            Order::Stop,
            Order::ComeBack,
        ];
        assert_eq!(others.map(|order| order.write()), [[0x69], [0x72], [0x97], [0xCF], [0x14], [0xBE], [0x0F]]);
    }

    #[test]
    fn a_thing_is_told_by_where_it_is() {
        let tile = Spot::Tile { at: Position { x: 0x0102, y: 0x0304, z: 7 }, index: 2 };
        let coin = Target { spot: tile, id: 0x0BD7 };
        let worn = Target { spot: Spot::Worn(3), id: 0x0B26 };
        let inside = Target { spot: Spot::Inside { container: 2, slot: 5 }, id: 9 };
        for (order, message) in [
            (Order::TurnWhenBlocked(true), &[0x2E, 0, 1][..]),
            (Order::LetEveryoneInspect(false), &[0xCE, 7]),
            (Order::Look(coin), &[0x8C, 2, 1, 4, 3, 7, 0xD7, 0x0B, 2][..]),
            (Order::Use { what: worn, window: 1 }, &[0x82, 0xFF, 0xFF, 3, 0, 0, 0x26, 0x0B, 0, 1]),
            (Order::UseWith(inside, coin), &[0x83, 0xFF, 0xFF, 0x42, 0, 5, 9, 0, 5, 2, 1, 4, 3, 7, 0xD7, 0x0B, 2]),
            (Order::UseOn { what: worn, creature: 8 }, &[0x84, 0xFF, 0xFF, 3, 0, 0, 0x26, 0x0B, 0, 8, 0, 0, 0]),
            (
                Order::Move { what: coin, to: worn.spot, amount: 50 },
                &[0x78, 2, 1, 4, 3, 7, 0xD7, 0x0B, 2, 0xFF, 0xFF, 3, 0, 0, 50, 0],
            ),
            (Order::Rotate(coin), &[0x85, 2, 1, 4, 3, 7, 0xD7, 0x0B, 2]),
            (Order::Pack(coin), &[0x8B, 2, 1, 4, 3, 7, 0xD7, 0x0B, 2]),
        ] {
            assert_eq!(order.write(), message, "{order:?}");
        }
    }

    #[test]
    fn the_hunt_of_a_party_is_told() {
        for (order, message) in [
            (Order::ResetPartyHunt, &[0x2B, 0][..]),
            (Order::PriceByLeader(true), &[0x2B, 1, 1]),
            (Order::TellPrices(vec![(9, 300)]), &[0x2B, 2, 1, 0, 9, 0, 0x2C, 1, 0, 0, 0, 0, 0, 0]),
        ] {
            assert_eq!(order.write(), message, "{order:?}");
        }
        assert_eq!(Order::TellPrices(vec![(9, 300); 9000]).write().len(), 4 + MOST_PRICES * 10);
    }

    #[test]
    fn a_container_is_told_by_its_window() {
        for (order, message) in [
            (Order::CloseContainer(3), &[0x87, 3][..]),
            (Order::OpenParent(3), &[0x88, 3]),
            (Order::TurnPage { window: 1, first: 0x0114, filter: 2 }, &[0xCC, 1, 0x14, 1, 2]),
            (Order::Sort { window: 1, by: 7, containers_first: true, nested: false }, &[0x75, 1, 0, 7, 1, 0]),
            (Order::Distribute { window: 1, nested: true }, &[0x75, 1, 1, 1]),
        ] {
            assert_eq!(order.write(), message, "{order:?}");
        }
    }

    #[test]
    fn loot_is_told_by_what_is_done_with_it() {
        let corpse = Target { spot: Spot::Tile { at: Position { x: 0x0102, y: 0x0304, z: 7 }, index: 2 }, id: 9 };
        let bag = Target { spot: Spot::Worn(3), id: 5 };
        let (loot, obtain) = (LootSide::Loot, LootSide::Obtain);
        for (order, message) in [
            (Order::Loot { what: corpse, with_others: false }, &[0x8F, 0, 2, 1, 4, 3, 7, 9, 0, 2][..]),
            (Order::Loot { what: corpse, with_others: true }, &[0x8F, 1, 2, 1, 4, 3, 7, 9, 0, 2]),
            (Order::LootNearby, &[0x8F, 2]),
            (Order::CollectReward(corpse), &[0xFF, 2, 1, 4, 3, 7, 9, 0, 2]),
            (
                Order::KeepLootIn { kind: 30, side: loot, container: Some(bag) },
                &[0x90, 0, 30, 0xFF, 0xFF, 3, 0, 0, 5, 0, 0],
            ),
            (
                Order::KeepLootIn { kind: 30, side: obtain, container: Some(bag) },
                &[0x90, 4, 30, 0xFF, 0xFF, 3, 0, 0, 5, 0, 0],
            ),
            (Order::KeepLootIn { kind: 30, side: loot, container: None }, &[0x90, 1, 30]),
            (Order::KeepLootIn { kind: 30, side: obtain, container: None }, &[0x90, 5, 30]),
            (Order::OpenLootPlace { kind: 2, side: loot }, &[0x90, 2, 2]),
            (Order::OpenLootPlace { kind: 2, side: obtain }, &[0x90, 6, 2]),
            (Order::KeepLootInMain(true), &[0x90, 3, 1]),
            (Order::LootList { accepts: true, things: vec![3031, 5] }, &[0x91, 1, 2, 0, 0xD7, 0x0B, 5, 0]),
        ] {
            assert_eq!(order.write(), message, "{order:?}");
        }
        let long = Order::LootList { accepts: false, things: vec![1; 5000] };
        assert_eq!(long.write().len(), 4 + 2 * MOST_IN_LOOT_LIST);
    }

    #[test]
    fn a_fight_is_told_by_the_number_of_the_creature() {
        for (order, message) in [
            (Order::Attack { creature: 0x0102, count: 3 }, &[0xA1, 2, 1, 0, 0, 3, 0, 0, 0][..]),
            (Order::Follow { creature: 0, count: 4 }, &[0xA2, 0, 0, 0, 0, 4, 0, 0, 0]),
            (Order::LookAt(9), &[0x8D, 9, 0, 0, 0]),
            (Order::Greet(9), &[0xEE, 9, 0, 0, 0]),
            (Order::SayToNpcs("hi".into()), &[0x96, 12, 2, 0, b'h', b'i', 0]),
            (Order::LeaveNpcs, &[0x9E]),
            (Order::LookInShop(0x0102, 5), &[0x79, 2, 1, 5]),
            (
                Order::Buy { ware: (0x0102, 0), amount: 300, ignores_capacity: true, in_bags: false },
                &[0x7A, 2, 1, 0, 44, 1, 1, 0],
            ),
            (Order::Sell { ware: (0x0102, 5), amount: 1, keeps_worn: true }, &[0x7B, 2, 1, 5, 1, 0, 1]),
            (Order::CloseShop, &[0x7C]),
            (Order::Tactics(Tactics { chases: true, is_secure: false, pvp: 2 }), &[0xA0, 1, 0, 2]),
        ] {
            assert_eq!(order.write(), message, "{order:?}");
        }
    }

    #[test]
    fn a_party_is_asked_for_by_the_number_of_the_player() {
        for (order, message) in [
            (Order::InviteToParty(0x0102), &[0xA3, 2, 1, 0, 0][..]),
            (Order::JoinParty(9), &[0xA4, 9, 0, 0, 0]),
            (Order::RevokeInvitation(9), &[0xA5, 9, 0, 0, 0]),
            (Order::PassLeadership(9), &[0xA6, 9, 0, 0, 0]),
            (Order::LeaveParty, &[0xA7]),
            (Order::ShareExperience(true), &[0xA8, 1]),
            (Order::JoinFight(9), &[0x8E, 9, 0, 0, 0]),
        ] {
            assert_eq!(order.write(), message, "{order:?}");
        }
    }

    #[test]
    fn a_spell_says_where_it_goes() {
        let at = Position { x: 0x0102, y: 0x0304, z: 7 };
        for (aim, end) in [
            (Aim::Ahead, &[0][..]),
            (Aim::Chosen(at), &[1, 2, 1, 4, 3, 7]),
            (Aim::Pointed(at), &[2, 2, 1, 4, 3, 7]),
            (Aim::Target, &[3]),
            (Aim::Own, &[4]),
        ] {
            let message = [&[0x96, 1, 2, 0, b'e', b'x'][..], end].concat();
            assert_eq!(Order::Cast { words: "ex".into(), aim }.write(), message);
        }
    }

    #[test]
    fn what_is_said_goes_with_who_hears_it() {
        let text = || "é".to_owned();
        for (order, message) in [
            (Order::Say(Voice::Yell, text()), &[0x96, 3, 1, 0, 0xE9, 0][..]),
            (Order::SayTo { name: "Bo".into(), text: text() }, &[0x96, 5, 2, 0, b'B', b'o', 1, 0, 0xE9, 0]),
            (Order::SayIn { channel: 3, text: text() }, &[0x96, 7, 3, 0, 1, 0, 0xE9, 0]),
            (Order::OpenChannel(0x0102), &[0x98, 2, 1]),
            (Order::Equip { id: 5, tier: None }, &[0x77, 5, 0]),
            (Order::Equip { id: 5, tier: Some(3) }, &[0x77, 5, 0, 3]),
            (Order::CloseChannel(7), &[0x99, 7, 0]),
            (Order::OpenPrivate("Bo".into()), &[0x9A, 2, 0, b'B', b'o']),
        ] {
            assert_eq!(order.write(), message, "{order:?}");
        }
    }
}
