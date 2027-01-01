// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

mod beasts;
mod guild;
mod profile;
mod store;

use kinetix_core::{Direction, Position, Way};

use crate::bytes::Output;
use crate::message::{OfferId, OfferPage, Tactics};
use crate::session::LEAVE;

pub use beasts::BeastRequest;
pub use guild::GuildRequest;
pub use profile::{InspectRequest, ProfilePage};
pub use store::{StoreAnswer, StoreRequest};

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
    /// Among what the search found in the locker.
    Found { in_inbox: bool, place: u8 },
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
const FOUND: u16 = 0x20;

impl Spot {
    fn write(self, out: Output) -> Output {
        match self {
            Self::Tile { at, .. } => out.u16(at.x).u16(at.y).u8(at.z),
            Self::Worn(slot) => out.u16(NOT_ON_MAP).u16(slot.into()).u8(0),
            Self::Inside { container, slot } => out.u16(NOT_ON_MAP).u16(CONTAINER | u16::from(container)).u8(slot),
            Self::Found { in_inbox, place } => out.u16(NOT_ON_MAP).u16(FOUND | u16::from(in_inbox)).u8(place),
        }
    }

    fn index(self) -> u8 {
        match self {
            Self::Tile { index, .. } => index,
            Self::Worn(_) => 0,
            Self::Inside { slot, .. } => slot,
            Self::Found { place, .. } => place,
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

/// What goes to the stash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stow {
    /// So many of the pile.
    Amount(u8),
    /// What is inside of it.
    Contents,
    /// Everything of the same kind that is where it is.
    Alike,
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
    /// The title that the character shows, by its number, or none with 0.
    ShowTitle(u8),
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
    /// Shows something to a player, who may answer with another thing.
    OfferTrade {
        what: Target,
        to: u32,
    },
    /// One of the things of the trade, by its place in the list.
    LookInTrade {
        is_theirs: bool,
        place: u8,
    },
    AcceptTrade,
    RejectTrade,
    Stow {
        what: Target,
        how: Stow,
    },
    TakeFromStash {
        id: u16,
        amount: u32,
    },
    OpenSearch,
    CloseSearch,
    /// Where in the locker the things of one kind are. Only some kinds have a tier.
    Search {
        id: u16,
        tier: Option<u8>,
    },
    LeaveMarket,
    /// Writes on the paper that the server showed with this number.
    WritePaper {
        number: u32,
        text: String,
    },
    /// Changes the list of names that the server showed with these numbers.
    WriteNames {
        kind: u8,
        number: u32,
        text: String,
    },
    /// Asks for the message of the guild, to write another.
    AskGuildMessage,
    WriteGuildMessage(String),
    /// Says that the client understands what only our server sends.
    KnowsExtras,
    /// Something of the window of the guilds, which only our server has.
    AskGuild(GuildRequest),
    Store(StoreRequest),
    Beasts(BeastRequest),
    /// A page of a player in the Cyclopedia. Zero is the character itself.
    Profile {
        player: u32,
        page: ProfilePage,
    },
    Inspect(InspectRequest),
    /// Everything about a kind of thing, for its page in the Cyclopedia.
    LookCloser(u16),
    /// Everything about a thing that is somewhere.
    LookCloserAt(Spot),
    /// Everything about what is sold in the shop, and how many of it.
    LookCloserInShop(u16, u8),
    /// Everything about something of the trade with a player.
    LookCloserInTrade {
        is_theirs: bool,
        place: u8,
    },
    AskQuests,
    /// Asks for the missions of a quest.
    AskMissions(u16),
    /// Which missions stay in sight from now on.
    FollowMissions {
        missions: Vec<u16>,
        /// Also the ones that begin later.
        new: bool,
        /// No longer the ones that are done.
        lets_go: bool,
    },
    /// Shows the offers of a page of the market, and whether the kind of thing has tiers.
    SeeOffers(OfferPage, bool),
    MakeOffer {
        sells: bool,
        id: u16,
        tier: Option<u8>,
        amount: u16,
        /// Of each one.
        price: u64,
        is_anonymous: bool,
    },
    CancelOffer(OfferId),
    AcceptOffer(OfferId, u16),
    /// Opens what something that was found is in.
    OpenFound {
        in_inbox: bool,
        place: u8,
    },
    /// Takes what the search found, as many as the character can carry.
    TakeFound {
        id: u16,
        tier: Option<u8>,
        in_inbox: bool,
    },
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

/// Of what only our server understands: what the client says it knows, and the guilds.
const KNOWS: u8 = 0;
/// Who the client says it is.
const NAME: &str = "Kinetix";
pub(crate) const GUILDS: u8 = 233;
/// How many missions can be counted.
const MOST_FOLLOWED: usize = 255;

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
            Self::ShowTitle(title) => code(0x81).u8(14).u8(*title),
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
            Self::OfferTrade { what, to } => what.write(code(0x7D)).u32(*to),
            Self::LookInTrade { is_theirs, place } => code(0x7E).u8((*is_theirs).into()).u8(*place),
            Self::AcceptTrade => code(0x7F),
            Self::RejectTrade => code(0x80),
            Self::Stow { what, how } => match how {
                Stow::Amount(amount) => what.write(code(0x28).u8(0)).u8(*amount),
                Stow::Contents => what.write(code(0x28).u8(1)),
                Stow::Alike => what.write(code(0x28).u8(2)),
            },
            Self::TakeFromStash { id, amount } => code(0x28).u8(3).u16(*id).u32(*amount),
            Self::LeaveMarket => code(0xF4),
            Self::WritePaper { number, text } => code(0x89).u32(*number).text(text),
            Self::AskGuildMessage => code(0x9B),
            Self::WriteGuildMessage(text) => code(0x9C).text(text),
            Self::KnowsExtras => code(0x32).u8(KNOWS).text(NAME),
            Self::AskGuild(request) => code(0x32).u8(GUILDS).text(request.as_str()),
            Self::AskQuests => code(0xF0),
            Self::AskMissions(quest) => code(0xF1).u16(*quest),
            Self::FollowMissions { missions, new, lets_go } => {
                let missions = missions.get(..MOST_FOLLOWED).unwrap_or(missions);
                let all = missions.iter().fold(code(0xD0).u8(missions.len() as u8), |out, mission| out.u16(*mission));
                all.u8((*new).into()).u8((*lets_go).into())
            }
            Self::WriteNames { kind, number, text } => code(0x8A).u8(*kind).u32(*number).text(text),
            Self::SeeOffers(OfferPage::History, _) => code(0xF5).u8(1),
            Self::SeeOffers(OfferPage::Own, _) => code(0xF5).u8(2),
            Self::SeeOffers(OfferPage::Of { id, tier }, has_tier) => {
                code(0xF5).u8(3).u16(*id).bytes(has_tier.then_some(*tier).as_slice())
            }
            Self::MakeOffer { sells, id, tier, amount, price, is_anonymous } => {
                let kind = code(0xF6).u8((*sells).into()).u16(*id).bytes(tier.as_slice());
                kind.u16(*amount).u64(*price).u8((*is_anonymous).into())
            }
            Self::Store(request) => request.write(),
            Self::Beasts(request) => request.write(),
            Self::Profile { player, page } => page.write(*player),
            Self::Inspect(request) => request.write(),
            Self::LookCloserAt(spot) => spot.write(code(0xCD).u8(0)),
            Self::LookCloserInShop(item, amount) => code(0xCD).u8(1).u16(*item).u8(*amount),
            Self::LookCloserInTrade { is_theirs, place } => code(0xCD).u8(2).u8((*is_theirs).into()).u8(*place),
            Self::LookCloser(item) => code(0xCD).u8(3).u16(*item).u8(1),
            Self::CancelOffer(offer) => code(0xF7).u32(offer.time).u16(offer.number),
            Self::AcceptOffer(offer, amount) => code(0xF8).u32(offer.time).u16(offer.number).u16(*amount),
            Self::OpenSearch => code(0x92),
            Self::CloseSearch => code(0x93),
            Self::Search { id, tier } => code(0x94).u16(*id).bytes(tier.as_slice()),
            Self::OpenFound { in_inbox, place } => Spot::Found { in_inbox: *in_inbox, place: *place }.write(code(0x95)),
            Self::TakeFound { id, tier, in_inbox } => code(0x29).u16(*id).bytes(tier.as_slice()).u8((!in_inbox).into()),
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
mod tests;
