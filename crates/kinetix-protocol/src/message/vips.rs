// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The characters that the player wants to know about, which the official client calls VIP.

use super::{Message, Result};
use crate::bytes::Input;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Vip {
    pub number: u32,
    pub name: String,
    pub about: String,
    pub icon: u32,
    /// The player is told when it comes.
    pub tells: bool,
    pub state: VipState,
    /// The groups it is in.
    pub groups: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VipState {
    #[default]
    Offline,
    Online,
    Pending,
    /// It uses an exercise weapon.
    Training,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VipGroup {
    pub number: u8,
    pub name: String,
    /// The player made it, and can change it.
    pub is_own: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VipNews {
    Told(Vip),
    Moved {
        number: u32,
        state: VipState,
    },
    /// All of them, and how many more the player can make.
    Groups {
        all: Vec<VipGroup>,
        free: u8,
    },
}

/// The official client shows the ones that it does not know as somebody who is there.
fn state(code: u8) -> VipState {
    match code {
        0 | 5 => VipState::Offline,
        2 => VipState::Pending,
        3 => VipState::Training,
        _ => VipState::Online,
    }
}

impl Input<'_> {
    pub(super) fn vips(&mut self, code: u8) -> Result<Message> {
        let news = match code {
            0xD2 => VipNews::Told(Vip {
                number: self.u32()?,
                name: self.text()?,
                about: self.text()?,
                icon: self.u32()?,
                tells: self.flag()?,
                state: state(self.u8()?),
                groups: (0..self.u8()?).map(|_| Ok(self.u8()?)).collect::<Result<_>>()?,
            }),
            0xD3 => VipNews::Moved { number: self.u32()?, state: state(self.u8()?) },
            _ => {
                let group = |it: &mut Self| Ok(VipGroup { number: it.u8()?, name: it.text()?, is_own: it.flag()? });
                let all = (0..self.u8()?).map(|_| group(self)).collect::<Result<_>>()?;
                VipNews::Groups { all, free: self.u8()? }
            }
        };
        Ok(Message::Vips(Box::new(news)))
    }
}
