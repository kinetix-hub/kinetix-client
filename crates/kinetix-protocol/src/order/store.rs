// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked of the store.

use crate::bytes::Output;
use crate::message::{StoreLink, StoreTarget};

/// What the player answered before something is paid.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum StoreAnswer {
    #[default]
    None,
    Name(String),
    World(String),
    Hireling {
        name: String,
        is_male: bool,
    },
    Character(String),
    /// Of who was only asked whether it is sure.
    Sure,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreRequest {
    Open,
    Show(StoreLink),
    Buy {
        offer: u32,
        with_tokens: bool,
        answer: StoreAnswer,
    },
    /// What is told about an offer.
    Describe(u32),
    /// What was paid, from the newest one, with this many lines in each page.
    OpenHistory(u8),
    TurnHistory {
        page: u32,
        lines: u8,
    },
    /// More about one of its lines.
    Examine(u32),
    GiveCoins {
        to: String,
        coins: u32,
    },
    NameHireling {
        name: String,
        offer: u32,
        hireling: u32,
    },
}

fn link(out: Output, link: &StoreLink) -> Output {
    let out = match &link.target {
        StoreTarget::Home => out.u8(0),
        StoreTarget::KnownPage(number) => out.u8(1).u8(*number),
        StoreTarget::Page { name, group } => out.u8(2).text(name).text(group),
        StoreTarget::KnownOffer(number) => out.u8(3).u8(*number),
        StoreTarget::Offer(number) => out.u8(4).u32(*number),
        StoreTarget::Search(text) => out.u8(5).text(text),
    };
    out.u8(link.sorting).u8(link.from)
}

impl StoreRequest {
    pub(super) fn write(&self) -> Output {
        let code = |code| Output::default().u8(code);
        match self {
            Self::Open => code(0xFA),
            Self::Show(what) => link(code(0xFB), what),
            Self::Buy { offer, with_tokens, answer } => {
                let out = code(0xFC).u32(*offer).u8((*with_tokens).into());
                match answer {
                    StoreAnswer::None => out.u8(0),
                    StoreAnswer::Name(name) => out.u8(1).text(name),
                    StoreAnswer::World(name) => out.u8(2).text(name),
                    StoreAnswer::Hireling { name, is_male } => out.u8(3).text(name).u8(if *is_male { 1 } else { 2 }),
                    StoreAnswer::Character(name) => out.u8(4).text(name),
                    StoreAnswer::Sure => out.u8(6),
                }
            }
            Self::Describe(offer) => code(0xE8).u32(*offer),
            Self::OpenHistory(lines) => code(0xFD).u8(*lines),
            Self::TurnHistory { page, lines } => code(0xFE).u32(*page).u8(*lines),
            Self::Examine(line) => code(0xC9).u32(*line),
            Self::GiveCoins { to, coins } => code(0xEF).text(to).u32(*coins),
            Self::NameHireling { name, offer, hireling } => code(0xEC).text(name).u32(*offer).u32(*hireling),
        }
    }
}
