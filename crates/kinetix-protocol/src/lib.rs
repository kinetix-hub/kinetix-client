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
    Account, AccountCharacter, AccountFacts, Achieved, Achievements, Against, AreaShare, AtlasNews, Augment, Badge,
    BeastClass, BeastKills, BeastLine, BeastLoot, BeastNews, BeastPage, BeastRank, BeastReach, BeastStrength,
    Belonging, BestBid, Blessed, BlessedLevel, Blessing, BlessingEvent, Blessings, Blocked, Boost, BossLine, BossNews,
    BossPlace, BossPlaces, BossRank, BossSteps, Bought, Bounties, Bounty, BountyPlace, BountyStage, Calendar,
    CalendarDay, CalendarGift, CalendarState, Candidate, Carried, Chances, Charm, CharmBook, CharmTarget, ChosenBoss,
    Closeness, CloserWindow, Container, Creature, CreaturePodium, DailyAnswer, DailyDeed, DailyGift, DailyGifts,
    DailyNews, DailyWall, Death, Defence, Difficulty, DifficultyNews, DifficultyQuestion, Donated, Dressed, Dweller,
    Echo, Effect, ElementParts, Followed, FollowedBeast, ForgeDeed, ForgeLuck, ForgeNews, ForgePair, ForgePast,
    ForgePrices, ForgeResult, ForgeStock, ForgeThing, Found, FoundAccount, Friend, FriendNews, Garment, General, Guild,
    GuildAnswer, GuildEmblem, GuildEvent, GuildInvitation, GuildList, GuildNews, GuildPage, GuildRank, GuildWar,
    Highscores, HouseLimits, HouseListing, HouseNews, HouseOutcome, HousePlans, HouseState, Hunted, Hunter, Icon,
    Imbued, Imbuement, Ingredient, Inside, Invitation, Item, ItemTypes, Joined, Kind, Lasting, ListedTeam, Look, Looks,
    LootPlace, LootPlaces, MARKET_TEXTS, MarketDay, MarketDetails, MarketPrice, Measure, Member, Message, MessageError,
    MessageProblem, Messages, Miscellany, Mission, Monk, News, NpcTalk, Occurrence, OfSkill, Offence, Offer, OfferEnd,
    OfferId, OfferPage, OnShrine, Openness, Origin, Outfit, OwnGuild, OwnTeam, Paper, PartyHunt, Passive, PassiveState,
    PastWar, Place, Player, Podium, Prey, PreyBonus, PreyNews, PreyRenewal, PreyState, ProficiencyNews, Profile,
    ProfileBase, ProfilePart, Quarry, Quest, RankGoal, RankLevel, Ranked, Rates, Reader, RerollClaim, Resistance,
    SLICES, Seen, ShapedPerk, Shop, Shrine, Skill, Skills, Skin, Source, Speech, SpellChange, SpellPart, Standing,
    StoreAmount, StoreBanner, StoreDeal, StoreEnd, StoreLine, StoreLink, StoreLook, StoreMark, StoreNews, StorePage,
    StorePart, StoreProduct, StoreQuestion, StoreSection, StoreSibling, StoreTarget, StoreTrouble, StoreWorld, Stored,
    Streak, Tactics, TalismanGift, TaskNews, TaskOffer, TaskOfferState, TaskWare, TeamGoal, TeamMember, TeamNews,
    TeamStatus, TeamTerms, Tenancy, Thing, Tile, Title, Toll, Trail, Unjust, Unjustified, Unseen, VESSELS, Victory,
    VictoryKind, Vip, VipGroup, VipNews, VipState, WarOffer, Wardrobe, Ware, WeaponSkill, WeeklyDelivery, WeeklyKill,
    WeeklyTasks, Wheel, WheelAccess, WheelGem, WheelNews, Worn, WornImbuements, WornThing,
};
pub use order::{
    Aim, AtlasRequest, BeastRequest, CREATURE, ForgeRequest, FriendRequest, GemRequest, GuildRequest, HighscoreRequest,
    HouseRequest, ImbuingRequest, InspectRequest, LootSide, MOST_IN_LOOT_LIST, MOST_PRICES, Order, PerkWork,
    PreyRequest, ProficiencyRequest, ProfilePage, RewardRequest, Spot, StoreAnswer, StoreRequest, Stow, Target,
    TaskRequest, TeamRequest, VipRequest, Voice, WardrobeRequest, WheelRequest,
};
pub use recording::{Recorded, Recorder, Recording};
pub use rsa::{BadKey, ServerKey};
pub use session::{PING, PING_BACK, SESSION_ENDED};
pub use xtea::Key;
