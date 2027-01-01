// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked about the list of the characters that the player wants to know about.

use crate::bytes::Output;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VipRequest {
    Add(String),
    Remove(u32),
    Change { number: u32, about: String, icon: u32, tells: bool, groups: Vec<u8> },
    AddGroup(String),
    NameGroup(u8, String),
    RemoveGroup(u8),
}

impl VipRequest {
    pub(super) fn write(&self) -> Output {
        let code = |code: u8| Output::default().u8(code);
        match self {
            Self::Add(name) => code(0xDC).text(name),
            Self::Remove(number) => code(0xDD).u32(*number),
            Self::Change { number, about, icon, tells, groups } => {
                let count = u8::try_from(groups.len()).unwrap_or(u8::MAX);
                let begun = code(0xDE).u32(*number).text(about).u32(*icon).u8((*tells).into()).u8(count);
                groups.iter().take(count.into()).fold(begun, |out, group| out.u8(*group))
            }
            Self::AddGroup(name) => code(0xDF).u8(1).text(name),
            Self::NameGroup(number, name) => code(0xDF).u8(2).u8(*number).text(name),
            Self::RemoveGroup(number) => code(0xDF).u8(3).u8(*number),
        }
    }
}
