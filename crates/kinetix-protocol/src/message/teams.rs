// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The teams that players make to do something together: the one that the player leads, and the ones that others lead.

use super::{Message, Result};
use crate::bytes::Input;

/// What the official client writes for a size or places that were left empty.
pub(crate) const UNSET: u16 = u16::MAX;
/// What it writes for a team that starts at once.
pub(crate) const AT_ONCE: u32 = 1;

/// What a team is for. Zero when it was not told which one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TeamGoal {
    Boss(u16),
    /// An area of the map and a part of it, which is zero for all of it.
    Hunt(u16, u16),
    Quest(u16),
    #[default]
    Other,
}

/// What a team asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TeamTerms {
    /// The least and the most, which are zero when anyone may come.
    pub levels: (u16, u16),
    /// A bit for each vocation, by its number. None of them for any.
    pub vocations: u8,
    /// `None` when it does not matter.
    pub size: Option<u16>,
    /// How many are free in the team of the player, and how many are taken in the ones of others.
    pub places: Option<u16>,
    /// `None` for at once.
    pub starts: Option<u32>,
    pub goal: TeamGoal,
}

/// Where somebody stands in a team.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum TeamStatus {
    #[default]
    Outside,
    /// Asked to join.
    Pending,
    Invited,
    Accepted,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TeamMember {
    pub character: u32,
    pub name: String,
    pub level: u16,
    pub vocation: u8,
    pub status: TeamStatus,
}

/// The team that the player leads.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OwnTeam {
    pub terms: TeamTerms,
    /// Who leads comes first.
    pub members: Vec<TeamMember>,
}

/// A team of somebody, and where the player stands in it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListedTeam {
    pub leader: u32,
    pub name: String,
    pub terms: TeamTerms,
    pub status: TeamStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TeamNews {
    /// What the player leads, if anything.
    Own(Option<OwnTeam>),
    Listed(Vec<ListedTeam>),
    /// The list was asked for too often.
    TooOften,
}

impl TeamStatus {
    fn of(number: u8) -> Self {
        match number {
            1 => Self::Pending,
            2 => Self::Invited,
            3 => Self::Accepted,
            4 => Self::Rejected,
            _ => Self::Outside,
        }
    }
}

impl Input<'_> {
    /// What the official client understands by the first byte is that it has to ask again. Our server tells with it
    /// that there is no team, and that it was asked too often. Nothing is asked again, so both are fine.
    pub(super) fn own_team(&mut self) -> Result<Message> {
        if self.u8()? != 0 {
            return Ok(Message::Teams(Box::new(TeamNews::Own(None))));
        }
        let terms = self.team_terms()?;
        let members = (0..self.u16()?).map(|_| self.team_member()).collect::<Result<_>>()?;
        Ok(Message::Teams(Box::new(TeamNews::Own(terms.map(|terms| OwnTeam { terms, members })))))
    }

    pub(super) fn listed_teams(&mut self) -> Result<Message> {
        if self.u8()? != 0 {
            return Ok(Message::Teams(Box::new(TeamNews::TooOften)));
        }
        let mut teams = Vec::new();
        for _ in 0..self.u16()? {
            let (leader, name) = (self.u32()?, self.text()?);
            let (terms, status) = (self.team_terms()?, TeamStatus::of(self.u8()?));
            teams.extend(terms.map(|terms| ListedTeam { leader, name, terms, status }));
        }
        Ok(Message::Teams(Box::new(TeamNews::Listed(teams))))
    }

    /// `None` when the team is for nothing, which is the one that does not exist.
    fn team_terms(&mut self) -> Result<Option<TeamTerms>> {
        let set = |number: u16| Some(number).filter(|number| *number != UNSET);
        let (levels, vocations) = ((self.u16()?, self.u16()?), self.u8()?);
        let (size, places, starts) = (self.u16()?, self.u16()?, self.u32()?);
        let goal = match self.u8()? {
            0 => return Ok(None),
            1 => TeamGoal::Boss(self.u16()?),
            2 => TeamGoal::Hunt(self.u16()?, self.u16()?),
            3 => TeamGoal::Quest(self.u16()?),
            _ => TeamGoal::Other,
        };
        Ok(Some(TeamTerms {
            levels,
            vocations,
            size: set(size).filter(|size| *size > 0),
            places: set(places),
            starts: Some(starts).filter(|starts| *starts > AT_ONCE),
            goal,
        }))
    }

    fn team_member(&mut self) -> Result<TeamMember> {
        Ok(TeamMember {
            character: self.u32()?,
            name: self.text()?,
            level: self.u16()?,
            vocation: self.u8()?,
            status: TeamStatus::of(self.u8()?),
        })
    }
}
