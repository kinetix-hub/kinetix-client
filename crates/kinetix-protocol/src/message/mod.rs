// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the server tells during the game. Messages come one after the other without their sizes, so every one has to
//! be known: after one that is not, there is no way to find where the next begins.

mod beasts;
mod bosses;
mod charms;
mod container;
mod depot;
mod guild;
mod hunt;
mod later;
mod layout;
mod loot;
mod magic;
mod map;
mod market;
mod news;
mod npc;
mod paper;
mod player;
mod pvp;
mod quests;
mod store;
mod things;
mod windows;

#[cfg(test)]
mod tests;

use kinetix_core::{Direction, ItemParts, Position};
use thiserror::Error;

use crate::bytes::{Input, ReadError};
use crate::login::Greeting;

pub use beasts::{
    BeastClass, BeastKills, BeastLine, BeastLoot, BeastNews, BeastPage, BeastRank, BeastReach, BeastStrength,
    FollowedBeast,
};
pub use bosses::{BossLine, BossNews, BossPlace, BossPlaces, BossRank, BossSteps, ChosenBoss};
pub use bosses::{Difficulty, DifficultyNews, DifficultyQuestion};
pub use charms::{Charm, CharmBook, CharmTarget};
pub use container::{Container, Inside};
pub use depot::{Found, Stored};
pub use guild::{
    Candidate, Guild, GuildAnswer, GuildEmblem, GuildEvent, GuildInvitation, GuildList, GuildNews, GuildPage,
    GuildRank, GuildWar, Joined, Member, OwnGuild, PastWar, RankGoal, RankLevel, WarOffer,
};
pub use hunt::{Hunted, Hunter, MarketPrice, PartyHunt};
pub use loot::{LootPlace, LootPlaces};
pub use magic::{Carried, Passive, PassiveState, SpellChange, SpellPart};
pub use market::{MARKET_TEXTS, MarketDay, MarketDetails, Offer, OfferEnd, OfferId, OfferPage};
pub use news::{Effect, News, Speech, Trail};
pub use npc::{NpcTalk, Shop, Ware};
pub use paper::Paper;
pub use player::{Boost, Monk, Player, Rates, Skill, Skills, Standing};
pub use pvp::{Blessed, BlessedLevel, Blessing, BlessingEvent, Blessings, Chances, Unjust, Unjustified};
pub use quests::{Followed, Mission, Quest};
pub use store::{
    StoreAmount, StoreBanner, StoreDeal, StoreEnd, StoreLine, StoreLink, StoreLook, StoreMark, StoreNews, StorePage,
    StorePart, StoreProduct, StoreQuestion, StoreSection, StoreSibling, StoreTarget, StoreTrouble, StoreWorld,
};
pub use things::{Creature, Echo, Icon, Item, Kind, Outfit, Podium, Thing};

/// The files of the game, as far as messages need them.
pub trait ItemTypes {
    /// `None` when there is no such item.
    fn parts(&self, item: u16) -> Option<ItemParts>;
}

impl<F: Fn(u16) -> Option<ItemParts>> ItemTypes for F {
    fn parts(&self, item: u16) -> Option<ItemParts> {
        self(item)
    }
}

/// How the character fights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tactics {
    /// Goes after who it attacks.
    pub chases: bool,
    /// Only reaches the players that the other choice allows.
    pub is_secure: bool,
    /// Dove, white hand, yellow hand and red fist, from 0.
    pub pvp: u8,
}

impl Default for Tactics {
    fn default() -> Self {
        Self { chases: false, is_secure: true, pvp: 0 }
    }
}

/// Everything on a tile, from the ground up. Empty when there is no tile.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub at: Position,
    pub things: Vec<Thing>,
}

/// How a message points to something on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Tile { at: Position, index: u8 },
    Creature(u32),
}

/// What a death takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toll {
    /// How much of the usual, in hundredths. It is less after an unfair fight.
    Part(u8),
    /// Nothing, because of the Adventurer's Blessing.
    Blessed,
    /// Nothing, because of where it was.
    Free,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// Said again when the player becomes someone else.
    Greeting(Greeting),
    /// The player is in the world, and the map comes next.
    InWorld,
    /// Everything around the player, who is at the center.
    Map {
        center: Position,
        tiles: Vec<Tile>,
    },
    /// The player went one tile to a side, and this came into view.
    Edge {
        center: Position,
        tiles: Vec<Tile>,
    },
    Tile(Tile),
    Added {
        at: Position,
        index: u8,
        thing: Thing,
    },
    Changed {
        place: Place,
        thing: Thing,
    },
    Turned {
        place: Place,
        creature: u32,
        direction: Direction,
        blocks: bool,
    },
    Removed(Place),
    Moved {
        from: Place,
        to: Position,
    },
    /// The player did not go anywhere and looks to this side.
    StepRefused(Direction),
    Creature {
        id: u32,
        news: News,
    },
    /// Level and color of the light of the world.
    WorldLight {
        level: u8,
        color: u8,
    },
    /// Hour and minute.
    WorldTime(u8, u8),
    Effects(Vec<Effect>),
    EffectEnded {
        at: Position,
        effect: u16,
    },
    Player(Player),
    Skills(Box<Skills>),
    /// Who the player is.
    Standing(Standing),
    /// What the player is under, one bit for each, and how much of the taint of Bakragore it has.
    Conditions {
        marks: u64,
        taint: u8,
    },
    Tactics(Tactics),
    /// The player attacks and follows nobody any more.
    TargetLost,
    /// Every spell that the character knows, by its number.
    Spells(Vec<u16>),
    Passive(Passive),
    /// Everything that changes a spell. What came before is over.
    SpellChanges(Vec<SpellChange>),
    /// Milliseconds until the spell can be cast again.
    SpellWaits {
        spell: u16,
        time: u32,
    },
    /// The same for every spell of a group.
    GroupWaits {
        group: u8,
        time: u32,
    },
    /// The same for using one thing with another.
    UseWaits(u32),
    /// Everything that is carried, also out of the containers that are open.
    Belongings(Vec<Carried>),
    /// Whether the player is where one rests.
    Rests(bool),
    Monk(Monk),
    /// What is in one of the places of the body, from 1 to 10.
    Worn {
        slot: u8,
        item: Option<Item>,
    },
    Container(Box<Container>),
    ContainerClosed(u8),
    /// Something changed in a container that is open.
    Inside {
        window: u8,
        change: Inside,
    },
    Speech(Speech),
    /// A text of the game itself. The mode says where and how it is shown.
    Text {
        mode: u8,
        /// Of the guild and the party.
        channel: Option<u16>,
        text: String,
    },
    /// An amount that floats over a tile, and the same said with words.
    Amount {
        mode: u8,
        at: Position,
        /// Each one with the number of its color. The second is zero when there is only one.
        amounts: [(u64, u8); 2],
        text: String,
    },
    Channels(Vec<(u16, String)>),
    ChannelOpened {
        channel: u16,
        name: String,
    },
    ChannelClosed(u16),
    /// Someone came to a channel or left it. The event is 0 when it came and 1 when it left.
    ChannelVisit {
        channel: u16,
        who: String,
        event: u8,
    },
    PrivateOpened(String),
    /// What is heard in this place again and again. Zero ends it.
    Ambience(u16),
    Music(u16),
    /// A sound that has no place.
    Heard(u16),
    /// Something that the server writes on the map of the player.
    MapMark {
        at: Position,
        icon: u8,
        text: String,
    },
    /// The character died. It stays out of the world until the player reads it.
    Died {
        toll: Toll,
        /// Whether something of the store can give back a part of it.
        can_redeem: bool,
    },
    /// Said when the character enters, and after each change of a container.
    LootPlaces(LootPlaces),
    Unjust(Unjust),
    /// Fights with other players that are still open.
    OpenFights(u8),
    Blessed(Blessed),
    Blessings(Box<Blessings>),
    Hunted(Hunted),
    /// Won or lost, before and after everything that changes it.
    Experience {
        raw: i64,
        total: i64,
    },
    PartyHunt(Box<PartyHunt>),
    /// What was sold in the market, on average. Said when the character enters.
    MarketPrices(Vec<MarketPrice>),
    /// Who the character talks to. With nobody, the talk is over.
    NpcTalk(NpcTalk),
    Shop(Box<Shop>),
    /// What one of two players gives the other. The own side comes first.
    TradeOffer {
        is_theirs: bool,
        name: String,
        items: Vec<Item>,
    },
    TradeClosed,
    /// How many of each thing are in the stash. Said when it is opened, and when something is taken out.
    Stash(Vec<(u16, u32)>),
    /// Whether the stash and the market can be used from where the character is.
    AtHand {
        stash: bool,
        market: bool,
    },
    /// Everything in the locker, for who searches it.
    Stored(Vec<Stored>),
    Found(Box<Found>),
    SearchClosed,
    /// The market opens, or what could be sold in it changed.
    Market {
        /// Offers that the character has.
        own: u8,
        goods: Vec<Stored>,
    },
    MarketClosed,
    MarketDetails(Box<MarketDetails>),
    Offers {
        page: OfferPage,
        buys: Vec<Offer>,
        sells: Vec<Offer>,
    },
    ShopClosed,
    /// Something to read, and maybe to write on.
    Paper(Box<Paper>),
    /// The names of who can enter a house or a door, one in each line. The two numbers go back with it.
    NameList {
        kind: u8,
        number: u32,
        text: String,
    },
    /// What the guild says to its members, to be written again.
    GuildMessage(String),
    /// What only our server tells, about guilds.
    Guild(Box<GuildAnswer>),
    Store(Box<StoreNews>),
    Beasts(Box<BeastNews>),
    /// Every quest that the character began.
    Quests(Vec<Quest>),
    /// The missions of one of them, as far as the character got.
    Missions {
        quest: u16,
        all: Vec<Mission>,
    },
    /// Every mission that stays in sight, and how many more there could be.
    Followed {
        free: u8,
        all: Vec<Followed>,
    },
    /// One of them is another now.
    FollowedChanged(Box<Followed>),
    /// How many of each thing the character could sell to who is trading.
    Goods(Vec<(u16, u16)>),
    /// How much there is of something that is only a number, such as the gold in the bank.
    Resource {
        kind: u8,
        amount: u64,
    },
    /// The coins of the account: every one, and the ones that can change hands.
    Coins {
        all: u32,
        transferable: u32,
    },
    /// The character left the world.
    Ended(u8),
    /// Read to the end, but no part of the client uses it yet.
    Later(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MessageProblem {
    #[error("it is not known")]
    Unknown,
    #[error(transparent)]
    Short(#[from] ReadError),
    #[error("the files of the game have no item {0}")]
    NoItem(u16),
    #[error("{what} cannot be {value}")]
    Value { what: &'static str, value: u16 },
    #[error("the map has not come yet")]
    NoMap,
}

/// The session cannot go on after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("message {code:#04x} at byte {at}, after {before:#04x}: {problem}")]
pub struct MessageError {
    pub code: u8,
    /// Where it begins in the package.
    pub at: usize,
    /// The one before it, which may be the one that was read wrong. Zero when it is the first.
    pub before: u8,
    pub problem: MessageProblem,
}

type Result<T> = std::result::Result<T, MessageProblem>;

/// Reads the messages of a session. Some depend on where the player is, which came in others.
#[derive(Debug, Clone, Default)]
pub struct Reader {
    center: Option<Position>,
}

impl Reader {
    /// The messages of a package, in order. After an error there are no more.
    pub fn read<'a, T: ItemTypes>(&'a mut self, package: &'a [u8], types: &'a T) -> Messages<'a, T> {
        Messages { reader: self, input: Input::new(package), size: package.len(), before: 0, types }
    }
}

pub struct Messages<'a, T> {
    reader: &'a mut Reader,
    input: Input<'a>,
    size: usize,
    before: u8,
    types: &'a T,
}

impl<T: ItemTypes> Iterator for Messages<'_, T> {
    type Item = std::result::Result<Message, MessageError>;

    fn next(&mut self) -> Option<Self::Item> {
        let at = self.size - self.input.left().len();
        let code = self.input.u8().ok()?;
        let read = self.message(code).map_err(|problem| {
            self.input = Input::new(&[]);
            MessageError { code, at, before: self.before, problem }
        });
        self.before = code;
        Some(read)
    }
}

impl<T: ItemTypes> Messages<'_, T> {
    fn message(&mut self, code: u8) -> Result<Message> {
        let input = &mut self.input;
        Ok(match code {
            0x0A | 0x0F => Message::InWorld,
            0x1C => input.npc_talk()?,
            0x2E => input.spells()?,
            0x5E => input.passive()?,
            0x9B => input.blessings()?,
            0x9C => input.blessed()?,
            0xB7 => input.unjust()?,
            0xB8 => Message::OpenFights(input.u8()?),
            0xC0 => input.loot_places()?,
            0x60 => input.spell_changes()?,
            0x2B => input.party_hunt()?,
            0xAF => input.experience()?,
            0xCC => self.hit()?,
            0xCD => self.market_prices()?,
            0xCE => Message::Hunted(Hunted::Used(input.u16()?)),
            0xCF => self.looted()?,
            0xD1 => self.killed()?,
            0x17 => Message::Greeting(Greeting::read(input)?),
            0x18 => Message::Ended(input.u8()?),
            0x28 => {
                let toll = match input.u8()? {
                    0 => Toll::Part(input.u8()?),
                    1 => Toll::Blessed,
                    2 => Toll::Free,
                    value => return Err(MessageProblem::Value { what: "the kind of a death", value: value.into() }),
                };
                Message::Died { toll, can_redeem: input.u8()? != 0 }
            }
            0x64 => {
                let center = input.position()?;
                self.reader.center = Some(center);
                Message::Map { center, tiles: self.area(map::Area::whole(center))? }
            }
            0x65..=0x68 => self.edge(code)?,
            0x69 => {
                let at = input.position()?;
                Message::Tile(Tile { at, things: self.tile()?.0 })
            }
            0x6A => {
                let (at, index) = (input.position()?, input.u8()?);
                Message::Added { at, index, thing: self.thing()? }
            }
            0x6B => self.changed()?,
            0x6C => Message::Removed(input.place()?),
            0x6D => Message::Moved { from: input.place()?, to: input.position()? },
            0x6E => self.container()?,
            0x6F => Message::ContainerClosed(input.u8()?),
            0x70..=0x72 => self.inside(code)?,
            0x78 => Message::Worn { slot: input.u8()?, item: Some(self.item()?) },
            0x79 => Message::Worn { slot: input.u8()?, item: None },
            0x7A => input.shop()?,
            0x7B => input.goods()?,
            0x7C => Message::ShopClosed,
            0x7D | 0x7E => self.trade_offer(code == 0x7E)?,
            0x7F => Message::TradeClosed,
            0x29 => input.stash()?,
            0x2A => Message::AtHand { stash: input.flag()?, market: input.flag()? },
            0x94 => self.stored()?,
            0x99 => self.found()?,
            0x9A => Message::SearchClosed,
            0x96 => self.paper()?,
            0x97 => self.name_list()?,
            0xF6 => self.market()?,
            0xF7 => Message::MarketClosed,
            0xF8 => self.market_details()?,
            0xF9 => self.offers()?,
            0xDF => input.coins()?,
            0xEE => input.resource()?,
            0x2F | 0x61 | 0x62 | 0x73 | 0xB9 | 0xBD | 0xD5..=0xD9 | 0xE6 => input.beasts(code)?,
            0x82 => Message::WorldLight { level: input.u8()?, color: input.u8()? },
            0x83 => Message::Effects(input.effects()?),
            0x85 => match input.u8()? {
                0 => Message::Ambience(input.u16()?),
                1 => Message::Music(input.u16()?),
                2 => Message::Heard(input.u16()?),
                value => return Err(MessageProblem::Value { what: "the kind of a sound", value: value.into() }),
            },
            0x84 => Message::EffectEnded { at: input.position()?, effect: input.u16()? },
            0x8B..=0x93 | 0x95 => return self.creature_news(code),
            0xA0 => Message::Player(input.player()?),
            0xA1 => Message::Skills(Box::new(input.skills()?)),
            0x9F => Message::Standing(input.standing()?),
            0xA2 => Message::Conditions { marks: input.u64()?, taint: input.u8()? },
            0xA3 => {
                input.u32()?;
                input.u32()?;
                Message::TargetLost
            }
            0xA4 => Message::SpellWaits { spell: input.u16()?, time: input.u32()? },
            0xA5 => Message::GroupWaits { group: input.u8()?, time: input.u32()? },
            0xA6 => Message::UseWaits(input.u32()?),
            0xA7 => Message::Tactics(Tactics { chases: input.flag()?, is_secure: input.flag()?, pvp: input.u8()? }),
            0xA9 => Message::Rests(input.flag()?),
            0xC1 => Message::Monk(input.monk()?),
            0xAA => Message::Speech(input.speech()?),
            0xAB => {
                let count = input.u8()?;
                Message::Channels((0..count).map(|_| Ok((input.u16()?, input.text()?))).collect::<Result<_>>()?)
            }
            0xAC | 0xB2 => {
                let opened = Message::ChannelOpened { channel: input.u16()?, name: input.text()? };
                for _present_then_invited in 0..2 {
                    for _ in 0..input.u16()? {
                        input.text()?;
                    }
                }
                opened
            }
            0xAE => Message::GuildMessage(input.text()?),
            0xD0 => input.followed()?,
            0x32 => input.extra(code)?,
            0xF0 => input.quests()?,
            0xF1 => input.missions()?,
            0xAD => Message::PrivateOpened(input.text()?),
            0xB3 => Message::ChannelClosed(input.u16()?),
            0xB4 => input.game_text()?,
            0xF3 => Message::ChannelVisit { channel: input.u16()?, who: input.text()?, event: input.u8()? },
            0xB5 => Message::StepRefused(input.direction()?),
            0xF5 => input.belongings()?,
            0xDD => match input.u8()? {
                0 => Message::MapMark { at: input.position()?, icon: input.u8()?, text: input.text()? },
                kind => {
                    input.world_map(kind)?;
                    Message::Later(code)
                }
            },
            0xEF => Message::WorldTime(input.u8()?, input.u8()?),
            _ => match input.store(code)? {
                Some(message) => message,
                None => {
                    self.later(code)?;
                    Message::Later(code)
                }
            },
        })
    }
}

impl Input<'_> {
    fn position(&mut self) -> Result<Position> {
        let (x, y, z) = (self.u16()?, self.u16()?, self.u8()?);
        match z {
            0..kinetix_core::FLOORS => Ok(Position { x, y, z }),
            _ => Err(MessageProblem::Value { what: "a floor", value: z.into() }),
        }
    }

    fn place(&mut self) -> Result<Place> {
        // No tile is so far to the east.
        const CREATURE: [u8; 2] = [0xFF; 2];
        if self.left().starts_with(&CREATURE) {
            self.u16()?;
            return Ok(Place::Creature(self.u32()?));
        }
        Ok(Place::Tile { at: self.position()?, index: self.u8()? })
    }

    fn direction(&mut self) -> Result<Direction> {
        Ok(match self.u8()? {
            0 => Direction::North,
            1 => Direction::East,
            2 => Direction::South,
            3 => Direction::West,
            value => return Err(MessageProblem::Value { what: "a direction", value: value.into() }),
        })
    }
}
