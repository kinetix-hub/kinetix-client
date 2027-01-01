// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the server told about guilds, and what the character may do in its own.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use kinetix_protocol::{
    Candidate, Guild, GuildAnswer, GuildEvent, GuildList, GuildNews, GuildPage, GuildRank, GuildWar, Joined, Member,
    OwnGuild, PastWar, RankLevel, WarOffer,
};

/// Everything goes away when the character leaves, and the lists when the window closes.
#[derive(Default)]
pub struct Known {
    pub rules: BTreeMap<String, u64>,
    /// Invitations, applications and declarations that wait for the player.
    pub notice: [u32; 3],
    pub own: Option<OwnGuild>,
    /// How far the clock of the server is from the one of this computer, in seconds.
    ahead: i64,
    pub guilds: Option<GuildList<Guild>>,
    pub members: Option<GuildList<Member>>,
    pub invited: Option<GuildList<Candidate>>,
    pub applied: Option<GuildList<Candidate>>,
    pub news: Option<GuildList<GuildNews>>,
    pub events: Option<GuildList<GuildEvent>>,
    pub public_events: Option<GuildList<GuildEvent>>,
    pub wars: Vec<GuildWar>,
    pub offers: Vec<WarOffer>,
    pub past_wars: Option<GuildList<PastWar>>,
    /// The guild that is looked at in its own window.
    pub page: Option<GuildPage>,
    pub page_members: Option<GuildList<Member>>,
    pub page_wars: Vec<GuildWar>,
}

impl Known {
    /// A rule that the server did not tell about counts as 0.
    pub fn rule(&self, name: &str) -> u64 {
        self.rules.get(name).copied().unwrap_or_default()
    }

    pub fn is_on(&self) -> bool {
        self.rule("enabled") == 1
    }

    pub fn joined(&self) -> Option<&Joined> {
        self.own.as_ref()?.joined.as_ref()
    }

    pub fn guild(&self) -> Option<&Guild> {
        Some(&self.joined()?.page.guild)
    }

    /// In the clock of the server.
    pub fn now(&self) -> i64 {
        clock().saturating_add(self.ahead)
    }

    /// `of_page` is the guild that is looked at in its own window.
    pub fn hear(&mut self, answer: &GuildAnswer, of_page: Option<u32>) {
        let own = self.guild().map(|guild| guild.id);
        match answer {
            GuildAnswer::Rules(rules) => self.rules.clone_from(rules),
            GuildAnswer::Notice(notice) => self.notice = *notice,
            GuildAnswer::Own(now) => {
                self.ahead = i64::try_from(now.now).unwrap_or_default().saturating_sub(clock());
                self.own = Some((**now).clone());
            }
            GuildAnswer::Page(page) if of_page == Some(page.guild.id) => self.page = Some((**page).clone()),
            GuildAnswer::Members { guild, list } if of_page == Some(*guild) => self.page_members = Some(list.clone()),
            GuildAnswer::Members { guild, list } if own == Some(*guild) => self.members = Some(list.clone()),
            GuildAnswer::Wars { guild, wars, .. } if of_page == Some(*guild) => self.page_wars.clone_from(wars),
            GuildAnswer::Wars { guild, wars, offers } if own == Some(*guild) => {
                self.wars.clone_from(wars);
                self.offers.clone_from(offers);
            }
            GuildAnswer::PastWars { guild, list } if own == Some(*guild) => self.past_wars = Some(list.clone()),
            GuildAnswer::Guilds(list) => self.guilds = Some(list.clone()),
            GuildAnswer::Invitations(list) => self.invited = Some(list.clone()),
            GuildAnswer::Applications(list) => self.applied = Some(list.clone()),
            GuildAnswer::News(list) => self.news = Some(list.clone()),
            GuildAnswer::Events(list) => self.events = Some(list.clone()),
            GuildAnswer::PublicEvents(list) => self.public_events = Some(list.clone()),
            _ => {}
        }
    }

    pub fn close_page(&mut self) {
        (self.page, self.page_members, self.page_wars) = (None, None, Vec::new());
    }

    /// What only the window needs.
    pub fn forget_lists(&mut self) {
        *self = Self {
            rules: std::mem::take(&mut self.rules),
            notice: self.notice,
            own: self.own.take(),
            ahead: self.ahead,
            ..Self::default()
        };
    }

    pub fn level(&self) -> RankLevel {
        self.joined().map_or(RankLevel::Member, |joined| joined.level)
    }

    /// From 0, which is the highest.
    pub fn place_of(&self, rank: u32) -> Option<usize> {
        self.joined()?.ranks.iter().position(|one| one.id == rank)
    }

    /// Nobody touches who is not below.
    pub fn is_below(&self, member: &Member) -> bool {
        let own = self.joined().and_then(|joined| self.place_of(joined.rank));
        own.zip(self.place_of(member.rank)).is_some_and(|(own, other)| own < other)
    }

    /// The ranks that the character may give, which are the ones below its own.
    pub fn given_ranks(&self) -> &[GuildRank] {
        let ranks = self.joined().and_then(|joined| joined.ranks.get(self.place_of(joined.rank)? + 1..));
        ranks.unwrap_or_default()
    }

    /// What may be announced for the moment that comes first.
    pub fn next_event(&self) -> Option<&GuildEvent> {
        let all = &self.events.as_ref()?.entries;
        all.iter().filter(|event| !self.has_begun(event)).min_by_key(|event| event.starts_at)
    }

    pub fn has_begun(&self, event: &GuildEvent) -> bool {
        i64::try_from(event.starts_at).is_ok_and(|starts| starts <= self.now())
    }
}

fn clock() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(now.as_secs()).unwrap_or_default()
}
