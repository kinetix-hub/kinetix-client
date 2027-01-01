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
    Blessed, BlessedLevel, Blessing, BlessingEvent, Blessings, Boost, Carried, Chances, Container, Creature, Echo,
    Effect, Followed, Found, Hunted, Hunter, Icon, Inside, Item, ItemTypes, Kind, LootPlace, LootPlaces, MARKET_TEXTS,
    MarketDay, MarketDetails, MarketPrice, Message, MessageError, MessageProblem, Messages, Mission, Monk, News,
    NpcTalk, Offer, OfferEnd, OfferId, OfferPage, Outfit, Paper, PartyHunt, Passive, PassiveState, Place, Player,
    Podium, Quest, Rates, Reader, Shop, Skill, Skills, Speech, SpellChange, SpellPart, Standing, Stored, Tactics,
    Thing, Tile, Toll, Trail, Unjust, Unjustified, Ware,
};
pub use order::{Aim, CREATURE, LootSide, MOST_IN_LOOT_LIST, MOST_PRICES, Order, Spot, Stow, Target, Voice};
pub use recording::{Recorded, Recorder, Recording};
pub use rsa::{BadKey, ServerKey};
pub use session::{PING, PING_BACK, SESSION_ENDED};
pub use xtea::Key;
