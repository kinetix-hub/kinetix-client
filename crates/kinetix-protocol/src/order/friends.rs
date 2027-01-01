// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked about the friendships between accounts.

use crate::bytes::Output;
use crate::message::Openness;

/// The numbers are of accounts, and the groups are as in `Friend`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendRequest {
    Friends,
    Invitations,
    Blocked,
    Invite(u32),
    Accept {
        account: u32,
        group: u8,
    },
    Decline(u32),
    Cancel(u32),
    Block(u32),
    Unblock(u32),
    Unfriend(u32),
    Regroup {
        account: u32,
        group: u8,
    },
    /// The account of the character with this name.
    Search(String),
    Badges,
    ShowBadge {
        number: u32,
        is_shown: bool,
    },
    Rules,
    SetRule(Openness),
}

impl FriendRequest {
    pub(super) fn write(&self) -> Output {
        let kind = |kind: u8| Output::default().u8(0x81).u8(kind);
        match self {
            Self::Friends => kind(0),
            Self::Invitations => kind(1),
            Self::Blocked => kind(2),
            Self::Invite(account) => kind(3).u32(*account),
            Self::Accept { account, group } => kind(4).u32(*account).u8(*group),
            Self::Decline(account) => kind(5).u32(*account),
            Self::Cancel(account) => kind(6).u32(*account),
            Self::Block(account) => kind(7).u32(*account),
            Self::Unblock(account) => kind(8).u32(*account),
            Self::Unfriend(account) => kind(9).u32(*account),
            Self::Regroup { account, group } => kind(10).u32(*account).u8(*group),
            Self::Search(name) => kind(11).text(name),
            Self::Badges => kind(12),
            Self::ShowBadge { number, is_shown } => kind(13).u32(*number).u8((*is_shown).into()),
            Self::Rules => kind(15),
            Self::SetRule(rule) => {
                let begun = kind(16).u8(rule.group).u8(rule.characters.into());
                begun.u8(rule.account.into()).u8(rule.inspection.into())
            }
        }
    }
}
