// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Bytes of the 15.40 protocol, without any network.

mod bytes;
mod frame;
mod login;
mod message;
mod order;
mod recording;
mod rsa;
mod session;
mod xtea;

pub use bytes::{Input, Output, ReadError};
pub use frame::{BodyError, Receiving, Sending, body_size, open_first, seal_login};
pub use login::{Challenge, Greeting, LoginError, LoginRequest, Reply};
pub use message::{
    BeastClass, BeastKills, BeastLine, BeastLoot, BeastNews, BeastPage, BeastRank, BeastReach, BeastStrength, Blessed,
    BlessedLevel, Blessing, BlessingEvent, Blessings, Boost, BossLine, BossNews, BossPlace, BossPlaces, BossRank,
    BossSteps, Candidate, Carried, Chances, Charm, CharmBook, CharmTarget, ChosenBoss, Container, Creature, Difficulty,
    DifficultyNews, DifficultyQuestion, Echo, Effect, Followed, FollowedBeast, Found, Guild, GuildAnswer, GuildEmblem,
    GuildEvent, GuildInvitation, GuildList, GuildNews, GuildPage, GuildRank, GuildWar, Hunted, Hunter, Icon, Inside,
    Item, ItemTypes, Joined, Kind, LootPlace, LootPlaces, MARKET_TEXTS, MarketDay, MarketDetails, MarketPrice, Member,
    Message, MessageError, MessageProblem, Messages, Mission, Monk, News, NpcTalk, Offer, OfferEnd, OfferId, OfferPage,
    Outfit, OwnGuild, Paper, PartyHunt, Passive, PassiveState, PastWar, Place, Player, Podium, Quest, RankGoal,
    RankLevel, Rates, Reader, Seen, Shop, Skill, Skills, Speech, SpellChange, SpellPart, Standing, StoreAmount,
    StoreBanner, StoreDeal, StoreEnd, StoreLine, StoreLink, StoreLook, StoreMark, StoreNews, StorePage, StorePart,
    StoreProduct, StoreQuestion, StoreSection, StoreSibling, StoreTarget, StoreTrouble, StoreWorld, Stored, Tactics,
    Thing, Tile, Toll, Trail, Unjust, Unjustified, WarOffer, Ware,
};
pub use order::{
    Aim, BeastRequest, CREATURE, GuildRequest, LootSide, MOST_IN_LOOT_LIST, MOST_PRICES, Order, Spot, StoreAnswer,
    StoreRequest, Stow, Target, Voice,
};
pub use recording::{Recorded, Recorder, Recording};
pub use rsa::{BadKey, ServerKey};
pub use session::{PING, PING_BACK, SESSION_ENDED};
pub use xtea::Key;
