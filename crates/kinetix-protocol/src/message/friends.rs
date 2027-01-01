// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The friendships between accounts: who the friends are, the invitations, the badges and who sees what.

use super::{Message, Outfit, Result};
use crate::bytes::Input;

/// Another account that is a friend, as its main character shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Friend {
    pub account: u32,
    pub character: u32,
    pub name: String,
    pub title: String,
    pub vocation: String,
    pub world: String,
    pub level: u16,
    pub outfit: Outfit,
    /// 3 is for the closest ones, 2 for friends and 1 for contacts.
    pub group: u8,
    pub since: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Invitation {
    /// Somebody invited the player, and not the other way around.
    pub is_received: bool,
    pub account: u32,
    pub name: String,
    pub title: String,
    /// The character that invited.
    pub by: String,
    pub at: u32,
}

/// An account that may no longer invite the player.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Blocked {
    pub account: u32,
    pub name: String,
    pub at: u32,
}

/// What an account tells of itself to who may see it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccountFacts {
    pub is_online: bool,
    pub last_login: u32,
    pub has_premium: bool,
    pub loyalty: String,
    pub badges: Vec<(u32, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccountCharacter {
    pub number: u32,
    pub name: String,
    pub is_main: bool,
    pub title: String,
    pub vocation: String,
    pub world: String,
    pub level: u16,
    pub is_online: bool,
    pub outfit: Outfit,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FoundAccount {
    pub account: u32,
    /// It is a friend already, or one of them invited the other.
    pub is_known: bool,
    pub is_blocked: bool,
    pub facts: Option<AccountFacts>,
    pub characters: Vec<AccountCharacter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Badge {
    pub number: u32,
    pub name: String,
    pub about: String,
    pub is_own: bool,
    /// The others see it.
    pub is_shown: bool,
}

/// What a group of friends may see. The group 0 is everybody else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Openness {
    pub group: u8,
    pub characters: bool,
    pub account: bool,
    /// What they wear.
    pub inspection: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendNews {
    /// The player has no main character, which all of this needs.
    NoMainCharacter,
    /// Why something was not done.
    Refused(String),
    NobodyFound,
    /// Somebody invited the player.
    Invited,
    /// Somebody accepted what the player sent.
    Befriended,
    Friends(Vec<Friend>),
    Invitations(Vec<Invitation>),
    Blocked(Vec<Blocked>),
    Account(FoundAccount),
    Badges(Vec<Badge>),
    Rules(Vec<Openness>),
}

impl Input<'_> {
    pub(super) fn friends(&mut self) -> Result<Option<Message>> {
        let news = match self.u8()? {
            0 => match self.u8()? {
                0 => FriendNews::NoMainCharacter,
                1 => FriendNews::Refused(self.text()?),
                2 => FriendNews::NobodyFound,
                _ => return Ok(None),
            },
            1 => FriendNews::Invited,
            2 => FriendNews::Friends((0..self.u16()?).map(|_| self.friend()).collect::<Result<_>>()?),
            3 => FriendNews::Invitations((0..self.u16()?).map(|_| self.invitation()).collect::<Result<_>>()?),
            4 => {
                let blocked = |it: &mut Self| Ok(Blocked { account: it.u32()?, name: it.text()?, at: it.u32()? });
                FriendNews::Blocked((0..self.u16()?).map(|_| blocked(self)).collect::<Result<_>>()?)
            }
            5 => FriendNews::Account(self.found_account()?),
            6 => FriendNews::Badges((0..self.u8()?).map(|_| self.badge()).collect::<Result<_>>()?),
            7 => FriendNews::Befriended,
            8 => FriendNews::Rules((0..self.u8()?).map(|_| self.openness()).collect::<Result<_>>()?),
            // The official client does nothing with the others, which have nothing more.
            _ => return Ok(None),
        };
        Ok(Some(Message::Friends(Box::new(news))))
    }

    fn friend(&mut self) -> Result<Friend> {
        Ok(Friend {
            account: self.u32()?,
            character: self.u32()?,
            name: self.text()?,
            title: self.text()?,
            vocation: self.text()?,
            world: self.text()?,
            level: self.u16()?,
            outfit: self.figure()?,
            group: self.u8()?,
            // ASSUMED(15.40): the official client keeps this number and shows it nowhere.
            since: self.u32()?,
        })
    }

    fn invitation(&mut self) -> Result<Invitation> {
        Ok(Invitation {
            is_received: self.flag()?,
            account: self.u32()?,
            name: self.text()?,
            title: self.text()?,
            by: self.text()?,
            at: self.u32()?,
        })
    }

    fn found_account(&mut self) -> Result<FoundAccount> {
        let (account, is_known, is_blocked) = (self.u32()?, self.flag()?, self.flag()?);
        let facts = if self.flag()? {
            Some(AccountFacts {
                is_online: self.flag()?,
                last_login: self.u32()?,
                has_premium: self.flag()?,
                loyalty: self.text()?,
                badges: (0..self.u8()?).map(|_| Ok((self.u32()?, self.text()?))).collect::<Result<_>>()?,
            })
        } else {
            None
        };
        let characters = (0..self.u8()?).map(|_| self.account_character()).collect::<Result<_>>()?;
        Ok(FoundAccount { account, is_known, is_blocked, facts, characters })
    }

    fn account_character(&mut self) -> Result<AccountCharacter> {
        Ok(AccountCharacter {
            number: self.u32()?,
            name: self.text()?,
            is_main: self.flag()?,
            title: self.text()?,
            vocation: self.text()?,
            world: self.text()?,
            level: self.u16()?,
            is_online: self.flag()?,
            outfit: self.figure()?,
        })
    }

    fn badge(&mut self) -> Result<Badge> {
        Ok(Badge {
            number: self.u32()?,
            name: self.text()?,
            about: self.text()?,
            is_own: self.flag()?,
            is_shown: self.flag()?,
        })
    }

    fn openness(&mut self) -> Result<Openness> {
        Ok(Openness { group: self.u8()?, characters: self.flag()?, account: self.flag()?, inspection: self.flag()? })
    }
}
