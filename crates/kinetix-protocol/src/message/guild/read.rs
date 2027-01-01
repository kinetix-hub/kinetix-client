// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! From the texts of the server to what they mean.

use std::str::FromStr;

use super::super::{Message, Result};
use super::*;
use crate::bytes::Input;
use crate::order::GUILDS;

impl Input<'_> {
    /// Something that only our server sends: a number for the system that it is about, and a text.
    pub(in crate::message) fn extra(&mut self, code: u8) -> Result<Message> {
        let (system, text) = (self.u8()?, self.text()?);
        let answer = if system == GUILDS { GuildAnswer::read(&text) } else { None };
        Ok(answer.map_or(Message::Later(code), |answer| Message::Guild(Box::new(answer))))
    }
}

/// The parts of a line, one after the other.
struct Parts<'a>(std::str::Split<'a, char>);

impl<'a> Parts<'a> {
    fn of(line: &'a str) -> (&'a str, Self) {
        let mut parts = line.split('\t');
        (parts.next().unwrap_or_default(), Self(parts))
    }

    fn whole(line: &'a str) -> Self {
        Self(line.split('\t'))
    }

    fn number<T: FromStr + Default>(&mut self) -> T {
        self.0.next().and_then(|part| part.parse().ok()).unwrap_or_default()
    }

    fn flag(&mut self) -> bool {
        self.0.next() == Some("1")
    }

    /// A backslash comes before what would end a part: `\n`, `\t` and `\\`.
    fn text(&mut self) -> String {
        let (mut text, mut letters) = (String::new(), self.0.next().unwrap_or_default().chars());
        while let Some(letter) = letters.next() {
            text.push(match letter {
                '\\' => match letters.next() {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some(other) => other,
                    None => break,
                },
                letter => letter,
            });
        }
        text
    }

    fn level(&mut self) -> RankLevel {
        match self.number::<u8>() {
            2 => RankLevel::ViceLeader,
            3 => RankLevel::Leader,
            _ => RankLevel::Member,
        }
    }

    fn list<T>(mut self, lines: std::str::Lines<'a>, read: fn(&mut Self) -> T) -> GuildList<T> {
        let (page, pages, total) = (self.number(), self.number(), self.number());
        GuildList { page, pages, total, entries: lines.map(|line| read(&mut Self::whole(line))).collect() }
    }

    fn guild(&mut self) -> Guild {
        Guild {
            id: self.number(),
            name: self.text(),
            emblem: self.number(),
            founded_at: self.number(),
            is_active: self.flag(),
            ends_at: self.number(),
            takes_applications: self.flag(),
            members: self.number(),
            online: self.number(),
        }
    }

    fn listed_guild(&mut self) -> Guild {
        let (id, name, emblem, members, online) =
            (self.number(), self.text(), self.number(), self.number(), self.number());
        let (is_active, takes_applications) = (self.flag(), self.flag());
        Guild { id, name, emblem, members, online, is_active, takes_applications, ..Guild::default() }
    }

    fn face(&mut self) -> Candidate {
        let (id, name, vocation, level) = (self.number(), self.text(), self.number(), self.number());
        Candidate { id, name, vocation, level, is_online: self.flag(), ..Candidate::default() }
    }

    fn candidate(&mut self) -> Candidate {
        let face = self.face();
        face.since(self.number(), self.text())
    }

    fn member(&mut self) -> Member {
        let who = self.face();
        let (rank, level, rank_name, title) = (self.number(), self.level(), self.text(), self.text());
        let who = who.since(self.number(), String::new());
        let (leaves_at, is_premium, is_held) = (self.number(), self.flag(), self.flag());
        Member { who, rank, level, rank_name, title, leaves_at, is_premium, is_held }
    }

    fn news(&mut self) -> GuildNews {
        GuildNews {
            at: self.number(),
            kind: self.number(),
            who: self.text(),
            whom: self.text(),
            gold: self.number(),
            detail: self.text(),
        }
    }

    fn event(&mut self) -> GuildEvent {
        GuildEvent {
            id: self.number(),
            guild: self.number(),
            guild_name: self.text(),
            emblem: self.number(),
            starts_at: self.number(),
            is_public: self.flag(),
            title: self.text(),
            by: self.text(),
            text: self.text(),
        }
    }

    fn war(&mut self) -> GuildWar {
        GuildWar {
            id: self.number(),
            enemy: self.number(),
            name: self.text(),
            emblem: self.number(),
            kills: self.number(),
            deaths: self.number(),
            limit: self.number(),
            started_at: self.number(),
            ends_at: self.number(),
            fee: self.number(),
            enemy_fee: self.number(),
        }
    }

    fn offer(&mut self) -> WarOffer {
        WarOffer {
            id: self.number(),
            enemy: self.number(),
            name: self.text(),
            emblem: self.number(),
            days: self.number(),
            limit: self.number(),
            fee: self.number(),
            enemy_fee: self.number(),
            at: self.number(),
            is_own: self.flag(),
            is_own_turn: self.flag(),
            is_accepted: self.flag(),
            comment: self.text(),
        }
    }

    fn past_war(&mut self) -> PastWar {
        PastWar {
            id: self.number(),
            enemy: self.number(),
            name: self.text(),
            kills: self.number(),
            deaths: self.number(),
            started_at: self.number(),
            ended_at: self.number(),
            how: self.number(),
            result: self.number(),
            prize: self.number(),
        }
    }

    fn invitation(&mut self) -> GuildInvitation {
        let (guild, name, emblem, at) = (self.number(), self.text(), self.number(), self.number());
        GuildInvitation { guild, name, emblem, at, refused_at: self.number(), message: self.text() }
    }

    fn rank(&mut self) -> GuildRank {
        let (id, level, members, name) = (self.number(), self.level(), self.number(), self.text());
        GuildRank { id, level, members, name, goal: RankGoal::of(self.number(), self.number()) }
    }
}

impl Candidate {
    fn since(self, at: u64, message: String) -> Self {
        Self { at, message, ..self }
    }
}

impl GuildPage {
    /// Whether the line was about this.
    fn read(&mut self, what: &str, parts: &mut Parts<'_>) -> bool {
        match what {
            "guild" => self.guild = parts.guild(),
            "leader" => self.leader = parts.text(),
            "description" => self.description = parts.text(),
            "hall" => self.hall = Some(parts.text()),
            _ => return false,
        }
        true
    }
}

fn own(lines: std::str::Lines<'_>) -> OwnGuild {
    let (mut own, mut joined, mut is_member) = (OwnGuild::default(), Joined::default(), false);
    for line in lines {
        let (what, mut parts) = Parts::of(line);
        is_member |= what == "guild";
        match what {
            "now" => own.now = parts.number(),
            "me" => {
                (own.id, own.name, own.is_premium) = (parts.number(), parts.text(), parts.flag());
                (own.level, own.gold) = (parts.number(), parts.number());
            }
            "invitation" => own.invitations.push(parts.invitation()),
            "application" => own.applications.push(parts.invitation()),
            "motto" => joined.motto = parts.text(),
            "bank" => joined.gold = parts.number(),
            "state" => {
                (joined.is_electing, joined.is_closed_by_war) = (parts.flag(), parts.flag());
                joined.officers = parts.number();
            }
            "seat" => {
                (joined.rank, joined.level, joined.title) = (parts.number(), parts.level(), parts.text());
                (joined.joined_at, joined.vote) = (parts.number(), parts.number());
            }
            "rank" => joined.ranks.push(parts.rank()),
            "vice" => joined.vices.push((parts.number(), parts.text())),
            "waiting" => {
                (joined.invited, joined.applicants) = (parts.number(), parts.number());
                (joined.offers, joined.wars) = (parts.number(), parts.number());
            }
            what => _ = joined.page.read(what, &mut parts),
        }
    }
    own.joined = is_member.then_some(joined);
    own
}

impl GuildAnswer {
    /// `None` for what this client does not know.
    fn read(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let (what, mut head) = Parts::of(lines.next()?);
        Some(match what {
            "rules" => Self::Rules(
                lines
                    .map(|line| {
                        let (name, mut parts) = Parts::of(line);
                        (name.to_owned(), parts.number())
                    })
                    .collect(),
            ),
            "notice" => Self::Notice([head.number(), head.number(), head.number()]),
            "done" => Self::Done(head.text()),
            "problem" => Self::Problem { asked: head.text(), why: head.text() },
            "changed" => {
                let about_own = head.flag();
                Self::Changed { about_own, guilds: head.0.filter_map(|guild| guild.parse().ok()).collect() }
            }
            "own" => Self::Own(Box::new(own(lines))),
            "page" => {
                let mut page = GuildPage::default();
                for line in lines {
                    let (what, mut parts) = Parts::of(line);
                    page.read(what, &mut parts);
                }
                Self::Page(Box::new(page))
            }
            "list" => Self::Guilds(head.list(lines, Parts::listed_guild)),
            "members" => Self::Members { guild: head.number(), list: head.list(lines, Parts::member) },
            "invitations" => Self::Invitations(head.list(lines, Parts::candidate)),
            "applications" => Self::Applications(head.list(lines, Parts::candidate)),
            "news" => Self::News(head.list(lines, Parts::news)),
            "events" => Self::Events(head.list(lines, Parts::event)),
            "public-events" => Self::PublicEvents(head.list(lines, Parts::event)),
            "wars" => {
                let (guild, mut wars, mut offers) = (head.number(), Vec::new(), Vec::new());
                for line in lines {
                    match Parts::of(line) {
                        ("war", mut parts) => wars.push(parts.war()),
                        ("offer", mut parts) => offers.push(parts.offer()),
                        _ => {}
                    }
                }
                Self::Wars { guild, wars, offers }
            }
            "past-wars" => Self::PastWars { guild: head.number(), list: head.list(lines, Parts::past_war) },
            _ => return None,
        })
    }
}
