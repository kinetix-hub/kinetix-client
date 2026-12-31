// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::{Direction, Way};

use crate::bytes::Output;
use crate::session::LEAVE;

/// How far something said in the open is heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Voice {
    #[default]
    Say,
    Whisper,
    Yell,
}

/// Something the player wants the character to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// One step. It takes the place of the one that the server had not begun.
    Step(Way),
    /// Gives up the step that did not begin.
    StopWalking,
    Turn(Direction),
    Say(Voice, String),
    SayTo {
        name: String,
        text: String,
    },
    SayIn {
        channel: u16,
        text: String,
    },
    /// Asks which channels can be opened.
    AskChannels,
    OpenChannel(u16),
    CloseChannel(u16),
    /// Asks whether someone exists, to talk in private.
    OpenPrivate(String),
    Leave,
}

impl Order {
    /// The message for the server.
    pub fn write(&self) -> Vec<u8> {
        let code = |code| Output::default().u8(code);
        // Only spells are aimed.
        let unaimed = |message: Output| message.u8(0);
        match self {
            Self::Step(Way::North) => code(0x65),
            Self::Step(Way::East) => code(0x66),
            Self::Step(Way::South) => code(0x67),
            Self::Step(Way::West) => code(0x68),
            Self::StopWalking => code(0x69),
            Self::Step(Way::NorthEast) => code(0x6A),
            Self::Step(Way::SouthEast) => code(0x6B),
            Self::Step(Way::SouthWest) => code(0x6C),
            Self::Step(Way::NorthWest) => code(0x6D),
            Self::Turn(Direction::North) => code(0x6F),
            Self::Turn(Direction::East) => code(0x70),
            Self::Turn(Direction::South) => code(0x71),
            Self::Turn(Direction::West) => code(0x72),
            Self::Say(voice, text) => {
                let mode = match voice {
                    Voice::Say => 1,
                    Voice::Whisper => 2,
                    Voice::Yell => 3,
                };
                unaimed(code(0x96).u8(mode).text(text))
            }
            Self::SayTo { name, text } => unaimed(code(0x96).u8(5).text(name).text(text)),
            Self::SayIn { channel, text } => unaimed(code(0x96).u8(7).u16(*channel).text(text)),
            Self::AskChannels => code(0x97),
            Self::OpenChannel(channel) => code(0x98).u16(*channel),
            Self::CloseChannel(channel) => code(0x99).u16(*channel),
            Self::OpenPrivate(name) => code(0x9A).text(name),
            Self::Leave => code(LEAVE),
        }
        .done()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_order_has_its_code() {
        let steps: Vec<u8> = Way::ALL.into_iter().flat_map(|way| Order::Step(way).write()).collect();
        assert_eq!(steps, [0x65, 0x66, 0x67, 0x68, 0x6A, 0x6B, 0x6C, 0x6D]);
        let others = [Order::StopWalking, Order::Turn(Direction::West), Order::AskChannels, Order::Leave];
        assert_eq!(others.map(|order| order.write()), [[0x69], [0x72], [0x97], [0x14]]);
    }

    #[test]
    fn what_is_said_goes_with_who_hears_it() {
        let text = || "é".to_owned();
        for (order, message) in [
            (Order::Say(Voice::Yell, text()), &[0x96, 3, 1, 0, 0xE9, 0][..]),
            (Order::SayTo { name: "Bo".into(), text: text() }, &[0x96, 5, 2, 0, b'B', b'o', 1, 0, 0xE9, 0]),
            (Order::SayIn { channel: 3, text: text() }, &[0x96, 7, 3, 0, 1, 0, 0xE9, 0]),
            (Order::OpenChannel(0x0102), &[0x98, 2, 1]),
            (Order::CloseChannel(7), &[0x99, 7, 0]),
            (Order::OpenPrivate("Bo".into()), &[0x9A, 2, 0, b'B', b'o']),
        ] {
            assert_eq!(order.write(), message, "{order:?}");
        }
    }
}
