// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What our server tells about guilds. The official game runs them on its website, so there is no official message: it
//! is a text with a line for each thing and a tab between its parts. What is missing or wrong in it counts as nothing.

mod read;

use std::collections::BTreeMap;

/// What the server answers about guilds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuildAnswer {
    /// The rules of the world, by their names.
    Rules(BTreeMap<String, u64>),
    /// How many things wait for an answer of the player: invitations, applications and declarations of war.
    Notice([u32; 3]),
    /// What was asked for is done.
    Done(String),
    /// What was asked for is not possible, and why.
    Problem {
        asked: String,
        why: String,
    },
    /// Something is another now. Nothing is told about it until it is asked for.
    Changed {
        about_own: bool,
        guilds: Vec<u32>,
    },
    Own(Box<OwnGuild>),
    Page(Box<GuildPage>),
    Guilds(GuildList<Guild>),
    Members {
        guild: u32,
        list: GuildList<Member>,
    },
    Invitations(GuildList<Candidate>),
    Applications(GuildList<Candidate>),
    News(GuildList<GuildNews>),
    Events(GuildList<GuildEvent>),
    /// What every guild announced for everyone.
    PublicEvents(GuildList<GuildEvent>),
    Wars {
        guild: u32,
        wars: Vec<GuildWar>,
        offers: Vec<WarOffer>,
    },
    PastWars {
        guild: u32,
        list: GuildList<PastWar>,
    },
}

/// One page of a list, counted from 0, as the server put it in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildList<T> {
    pub page: u32,
    pub pages: u32,
    /// In all of the pages.
    pub total: u32,
    pub entries: Vec<T>,
}

/// Moments are in seconds since 1970, and 0 for never.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Guild {
    pub id: u32,
    pub name: String,
    /// See `GuildEmblem`.
    pub emblem: u32,
    pub founded_at: u64,
    /// Has all the vice leaders that it needs to begin.
    pub is_active: bool,
    /// When it is disbanded for lack of vice leaders, or its election ends.
    pub ends_at: u64,
    pub takes_applications: bool,
    pub members: u32,
    pub online: u32,
}

/// The picture of a guild, which the server keeps as one number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuildEmblem {
    /// Counted from 1.
    pub pattern: u8,
    /// Two of the colors of the outfits.
    pub colors: [u8; 2],
    /// Counted from 1, and 0 for none.
    pub symbol: u8,
}

impl GuildEmblem {
    pub const PATTERNS: u8 = 20;
    pub const SYMBOLS: u8 = 46;

    /// `None` for a guild without one, and for what this client does not know.
    pub fn of(number: u32) -> Option<Self> {
        let [pattern, first, second, symbol] = number.to_be_bytes();
        let is_known = (1..=Self::PATTERNS).contains(&pattern) && symbol <= Self::SYMBOLS;
        is_known.then_some(Self { pattern, colors: [first, second], symbol })
    }

    pub fn number(self) -> u32 {
        u32::from_be_bytes([self.pattern, self.colors[0], self.colors[1], self.symbol])
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuildPage {
    pub guild: Guild,
    pub leader: String,
    pub description: String,
    pub hall: Option<String>,
}

/// The character, its guild if there is one, and what it waits for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OwnGuild {
    /// The clock of the server.
    pub now: u64,
    pub id: u32,
    pub name: String,
    pub is_premium: bool,
    pub level: u32,
    /// What the character has in the bank.
    pub gold: u64,
    pub invitations: Vec<GuildInvitation>,
    pub applications: Vec<GuildInvitation>,
    pub joined: Option<Joined>,
}

/// An invitation of a guild, or an application to it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuildInvitation {
    pub guild: u32,
    pub name: String,
    pub emblem: u32,
    pub at: u64,
    pub refused_at: u64,
    pub message: String,
}

/// What only a member knows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Joined {
    pub page: GuildPage,
    pub motto: String,
    pub gold: u64,
    pub is_electing: bool,
    /// Nobody can be invited during a war that the guild declared.
    pub is_closed_by_war: bool,
    /// Leader and vice leaders that count.
    pub officers: u32,
    pub rank: u32,
    pub level: RankLevel,
    pub title: String,
    pub joined_at: u64,
    /// Who the character voted for, and 0 for nobody.
    pub vote: u32,
    /// From the highest.
    pub ranks: Vec<GuildRank>,
    pub vices: Vec<(u32, String)>,
    pub invited: u32,
    pub applicants: u32,
    pub offers: u32,
    pub wars: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum RankLevel {
    #[default]
    Member,
    ViceLeader,
    Leader,
}

/// When members get a rank by themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RankGoal {
    #[default]
    Never,
    Days(u32),
    Level(u32),
    AchievementPoints(u32),
}

impl RankGoal {
    pub fn of(kind: u8, amount: u32) -> Self {
        match kind {
            1 => Self::Days(amount),
            2 => Self::Level(amount),
            3 => Self::AchievementPoints(amount),
            _ => Self::Never,
        }
    }

    pub fn parts(self) -> (u8, u32) {
        match self {
            Self::Never => (0, 0),
            Self::Days(amount) => (1, amount),
            Self::Level(amount) => (2, amount),
            Self::AchievementPoints(amount) => (3, amount),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuildRank {
    pub id: u32,
    pub level: RankLevel,
    pub members: u32,
    pub name: String,
    pub goal: RankGoal,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Member {
    pub who: Candidate,
    pub rank: u32,
    pub level: RankLevel,
    pub rank_name: String,
    pub title: String,
    /// When the character will be deleted.
    pub leaves_at: u64,
    pub is_premium: bool,
    /// Gets no rank by itself.
    pub is_held: bool,
}

/// Someone who was invited, who applied or who joined, and when.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Candidate {
    pub id: u32,
    pub name: String,
    pub vocation: u8,
    pub level: u32,
    pub is_online: bool,
    pub at: u64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuildNews {
    pub at: u64,
    pub kind: u32,
    pub who: String,
    pub whom: String,
    pub gold: u64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuildEvent {
    pub id: u32,
    pub guild: u32,
    pub guild_name: String,
    pub emblem: u32,
    pub starts_at: u64,
    pub is_public: bool,
    pub title: String,
    pub by: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuildWar {
    pub id: u32,
    pub enemy: u32,
    pub name: String,
    pub emblem: u32,
    pub kills: u32,
    pub deaths: u32,
    pub limit: u32,
    pub started_at: u64,
    pub ends_at: u64,
    pub fee: u64,
    pub enemy_fee: u64,
}

/// A war that one of the guilds wants and that did not begin.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WarOffer {
    pub id: u32,
    pub enemy: u32,
    pub name: String,
    pub emblem: u32,
    pub days: u32,
    pub limit: u32,
    pub fee: u64,
    pub enemy_fee: u64,
    pub at: u64,
    pub is_own: bool,
    /// The other guild waits for an answer.
    pub is_own_turn: bool,
    pub is_accepted: bool,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PastWar {
    pub id: u32,
    pub enemy: u32,
    pub name: String,
    pub kills: u32,
    pub deaths: u32,
    pub started_at: u64,
    pub ended_at: u64,
    /// Limit of kills, time, surrender or a guild that was disbanded, from 1.
    pub how: u32,
    /// Draw, won or lost, from 0.
    pub result: u32,
    pub prize: u64,
}
