// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The quests that the character began, their missions, and the ones that are followed.

use super::{Message, Result};
use crate::bytes::Input;

/// What the server writes at the end of the name of a mission that is done. It is the only way it says so.
const DONE: &str = "(completed)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quest {
    pub number: u16,
    pub name: String,
    pub is_done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mission {
    /// No other mission has it, not even one of another quest.
    pub number: u16,
    pub name: String,
    pub text: String,
    pub is_done: bool,
}

/// A mission that stays in sight, and of which quest it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Followed {
    pub quest: u16,
    pub quest_name: String,
    pub mission: Mission,
}

impl Input<'_> {
    pub(super) fn quests(&mut self) -> Result<Message> {
        let count = self.u16()?;
        let quest = |_| Ok(Quest { number: self.u16()?, name: self.text()?, is_done: self.flag()? });
        Ok(Message::Quests((0..count).map(quest).collect::<Result<_>>()?))
    }

    pub(super) fn missions(&mut self) -> Result<Message> {
        let (quest, count) = (self.u16()?, self.u8()?);
        let mission = |_| {
            let number = self.u16()?;
            self.mission(number)
        };
        Ok(Message::Missions { quest, all: (0..count).map(mission).collect::<Result<_>>()? })
    }

    pub(super) fn followed(&mut self) -> Result<Message> {
        if !self.flag()? {
            return Ok(Message::FollowedChanged(Box::new(self.one_followed()?)));
        }
        let free = self.u8()?;
        let all = (0..self.u8()?).map(|_| self.one_followed()).collect::<Result<_>>()?;
        Ok(Message::Followed { free, all })
    }

    fn one_followed(&mut self) -> Result<Followed> {
        let (number, quest, quest_name) = (self.u16()?, self.u16()?, self.text()?);
        Ok(Followed { quest, quest_name, mission: self.mission(number)? })
    }

    fn mission(&mut self, number: u16) -> Result<Mission> {
        let (name, text) = (self.text()?, self.text()?);
        let is_done = name.contains(DONE);
        let name = name.replace(DONE, "").trim().to_owned();
        Ok(Mission { number, name, text, is_done })
    }
}
