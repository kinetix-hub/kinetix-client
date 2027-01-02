// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Everything that the server can tell, one kind for each message.

use kinetix_core::{Direction, Position};

use super::{
    AtlasNews, BeastNews, Blessed, Blessings, Calendar, Carried, Closeness, CloserWindow, Container, CreaturePodium,
    DailyNews, Effect, Followed, ForgeNews, Found, FriendNews, GuildAnswer, Highscores, HouseNews, Hunted, Inside,
    Item, LootPlaces, MarketDetails, MarketPrice, Mission, Monk, News, NpcTalk, Offer, OfferPage, Paper, PartyHunt,
    Passive, Player, PreyNews, ProficiencyNews, Profile, Quest, Seen, Shop, Shrine, Skills, Speech, SpellChange,
    Standing, StoreNews, Stored, TaskNews, TeamNews, Thing, Toll, Unjust, VipNews, Wardrobe, WheelNews, Worn,
    WornImbuements,
};
use crate::login::Greeting;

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
    /// Things that the player wants to know everything about.
    Closer {
        window: CloserWindow,
        things: Vec<Seen>,
    },
    /// A player that is looked at closely, by its number, with all that it wears.
    CloserPlayer {
        player: u32,
        worn: Box<Worn>,
    },
    /// Who of this player and the character may look closely at the other.
    Closeness {
        player: u32,
        closeness: Closeness,
    },
    /// A page of a character in the Cyclopedia.
    Profile(Box<Profile>),
    /// Every quest that the character began.
    Quests(Vec<Quest>),
    /// The window where the player chooses how somebody looks.
    Wardrobe(Box<Wardrobe>),
    CreaturePodium(Box<CreaturePodium>),
    Atlas(AtlasNews),
    Houses(Box<HouseNews>),
    Prey(Box<PreyNews>),
    Tasks(Box<TaskNews>),
    /// Opens the window where a creature is chosen to fight in the Soulpit. It tells whose Animus Mastery the
    /// character has.
    Soulseals(Vec<u16>),
    /// The wall of the daily rewards.
    Daily(Box<DailyNews>),
    /// Who is the best at something, or nothing when that is not known.
    Highscores(Option<Box<Highscores>>),
    /// The characters that the player wants to know about.
    Vips(Box<VipNews>),
    /// The friendships between accounts.
    Friends(Box<FriendNews>),
    /// The teams that players make to do something together.
    Teams(Box<TeamNews>),
    /// It opens the calendar of the anniversary, or shows it again.
    Calendar(Box<Calendar>),
    Forge(Box<ForgeNews>),
    /// What the character learned about its weapons.
    Proficiency(Box<ProficiencyNews>),
    /// The Wheel of Destiny of a character, or what came of a gem.
    Wheel(Box<WheelNews>),
    /// The window where things are imbued.
    Shrine(Box<Shrine>),
    ShrineClosed,
    /// Everything worn that can be imbued.
    WornImbuements(Vec<WornImbuements>),
    /// What came of something that was done in a window. `kind` says which one and how it went.
    Outcome {
        kind: u8,
        text: String,
        /// Zero in those that do not have one.
        value: u32,
    },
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
