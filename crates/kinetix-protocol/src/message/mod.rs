// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the server tells during the game. Messages come one after the other without their sizes, so every one has to
//! be known: after one that is not, there is no way to find where the next begins.

mod atlas;
mod beasts;
mod bosses;
mod charms;
mod closer;
mod container;
mod depot;
mod forge;
mod friends;
mod guild;
mod highscores;
mod houses;
mod hunt;
mod imbuing;
mod kinds;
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
mod prey;
mod problem;
mod proficiency;
mod profile;
mod pvp;
mod quests;
mod rewards;
mod store;
mod tasks;
mod teams;
mod things;
mod vips;
mod wardrobe;
mod wheel;
mod windows;

#[cfg(test)]
mod tests;

use kinetix_core::{Direction, ItemParts, Position};

use crate::bytes::Input;
use crate::login::Greeting;

pub use atlas::{AreaShare, AtlasNews, Donated, Dweller, Occurrence};
pub use beasts::{
    BeastClass, BeastKills, BeastLine, BeastLoot, BeastNews, BeastPage, BeastRank, BeastReach, BeastStrength,
    FollowedBeast,
};
pub use bosses::{BossLine, BossNews, BossPlace, BossPlaces, BossRank, BossSteps, ChosenBoss};
pub use bosses::{Difficulty, DifficultyNews, DifficultyQuestion};
pub use charms::{Charm, CharmBook, CharmTarget};
pub use closer::{Closeness, CloserWindow, Seen, Worn, WornThing};
pub use container::{Container, Inside};
pub use depot::{Found, Stored};
pub use forge::{
    ForgeDeed, ForgeLuck, ForgeNews, ForgePair, ForgePast, ForgePrices, ForgeResult, ForgeStock, ForgeThing,
};
pub use friends::{
    AccountCharacter, AccountFacts, Badge, Blocked, FoundAccount, Friend, FriendNews, Invitation, Openness,
};
pub use guild::{
    Candidate, Guild, GuildAnswer, GuildEmblem, GuildEvent, GuildInvitation, GuildList, GuildNews, GuildPage,
    GuildRank, GuildWar, Joined, Member, OwnGuild, PastWar, RankGoal, RankLevel, WarOffer,
};
pub use highscores::{Highscores, Measure, Ranked};
pub use houses::{BestBid, HouseLimits, HouseListing, HouseNews, HouseOutcome, HousePlans, HouseState, Tenancy};
pub use hunt::{Hunted, Hunter, MarketPrice, PartyHunt};
pub use imbuing::{Imbued, Imbuement, Ingredient, Lasting, OnShrine, Shrine, WornImbuements};
pub use kinds::{Message, Place, Tactics, Tile};
pub use loot::{LootPlace, LootPlaces};
pub use magic::{Carried, Passive, PassiveState, SpellChange, SpellPart};
pub use market::{MARKET_TEXTS, MarketDay, MarketDetails, Offer, OfferEnd, OfferId, OfferPage};
pub use news::{Effect, News, Speech, Trail};
pub use npc::{NpcTalk, Shop, Ware};
pub use paper::Paper;
pub use player::{Boost, Monk, Player, Rates, Skill, Skills, Standing};
pub use prey::{Prey, PreyBonus, PreyNews, PreyRenewal, PreyState, Quarry};
pub use problem::{MessageError, MessageProblem};
pub use proficiency::{ProficiencyNews, ShapedPerk, WeaponSkill};
pub use profile::{
    Account, Achieved, Achievements, Against, Augment, Belonging, Bought, Death, Defence, ElementParts, General, Look,
    Looks, Miscellany, OfSkill, Offence, Origin, Part as ProfilePart, Profile, ProfileBase, Resistance, Title, Unseen,
    Victory, VictoryKind,
};
pub use pvp::{Blessed, BlessedLevel, Blessing, BlessingEvent, Blessings, Chances, Toll, Unjust, Unjustified};
pub use quests::{Followed, Mission, Quest};
pub use rewards::{
    Calendar, CalendarDay, CalendarGift, CalendarState, DailyAnswer, DailyDeed, DailyGift, DailyGifts, DailyNews,
    DailyWall, Streak,
};
pub use store::{
    StoreAmount, StoreBanner, StoreDeal, StoreEnd, StoreLine, StoreLink, StoreLook, StoreMark, StoreNews, StorePage,
    StorePart, StoreProduct, StoreQuestion, StoreSection, StoreSibling, StoreTarget, StoreTrouble, StoreWorld,
};
pub use tasks::{
    Bounties, Bounty, BountyPlace, BountyStage, RerollClaim, TalismanGift, TaskNews, TaskOffer, TaskOfferState,
    TaskWare, WeeklyDelivery, WeeklyKill, WeeklyTasks,
};
pub(crate) use teams::{AT_ONCE, UNSET};
pub use teams::{ListedTeam, OwnTeam, TeamGoal, TeamMember, TeamNews, TeamStatus, TeamTerms};
pub use things::{Creature, Echo, Icon, Item, Kind, Outfit, Podium, Thing};
pub use vips::{Vip, VipGroup, VipNews, VipState};
pub use wardrobe::{CreaturePodium, Dressed, Garment, Skin, Source, Wardrobe};
pub use wheel::{SLICES, VESSELS, Wheel, WheelAccess, WheelGem, WheelNews};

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
            0x28 => Message::Died { toll: input.toll()?, can_redeem: input.u8()? != 0 },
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
            0x76 => self.closer()?,
            0x77 => Message::Closeness { player: input.u32()?, closeness: input.closeness()? },
            0xC3 | 0xC6 | 0xC7 => input.houses(code)?,
            0xC2 => input.creature_podium()?,
            0xC8 => input.wardrobe()?,
            0xE7..=0xE9 => input.preys(code)?,
            0x5B => input.tasks()?,
            0xBA => input.soulseals()?,
            0x5D => self.worn_imbuements()?,
            0x5F => input.wheel()?,
            0xC5 => input.gem_news()?,
            0x5C => input.held_weapon()?,
            0xC4 => input.weapon_skill()?,
            0xBB => input.perk_offers()?,
            0x86 => input.forge_prices()?,
            0x87 => self.forge_stock()?,
            0x88 => input.forge_past()?,
            0x89 => Message::Forge(Box::new(ForgeNews::Closed)),
            0x8A => self.forge_result()?,
            0xDE | 0xE2..=0xE5 => input.daily(code)?,
            0x5A => input.calendar()?,
            0xB1 => input.highscores()?,
            0xD2..=0xD4 => input.vips(code)?,
            0x2C => input.own_team()?,
            0x2D => input.listed_teams()?,
            0x74 => input.friends()?.unwrap_or(Message::Later(code)),
            0xEB => self.shrine()?,
            0xEC => Message::ShrineClosed,
            0xED => input.outcome()?,
            0xDA => self.profile()?,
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
                kind => input.atlas(kind)?,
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
