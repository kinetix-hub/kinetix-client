// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::{EffectSource, Position, SoundSource};

use super::{Creature, Echo, Icon, ItemTypes, Kind, Message, MessageProblem, Messages, Outfit, Result};
use crate::bytes::Input;

/// What changed in a creature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    Health(u8),
    Light {
        level: u8,
        color: u8,
    },
    Outfit(Outfit),
    Speed {
        base: u16,
        now: u16,
    },
    Skull(u8),
    Shield(u8),
    Blocks(bool),
    /// Color of the frame around it, and whether it stays or only shines once.
    Frame {
        stays: bool,
        color: u8,
    },
    Kind(Kind),
    Icons(Vec<Icon>),
    Echo(Option<Echo>),
    /// Of someone in the party, in a hundred.
    Mana(u8),
    /// Whether someone in the party is near enough to know how much life and mana is left.
    IsNear(bool),
    Vocation(u8),
    Whole(Box<Creature>),
}

/// Something that is seen for a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Starts after these milliseconds.
    Shown {
        at: Position,
        effect: u16,
        wait: u16,
        source: EffectSource,
    },
    Flies(Trail),
    Sound {
        at: Position,
        sound: u16,
        source: SoundSource,
        /// Comes a moment after the others, such as the hit of what was thrown.
        is_late: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trail {
    pub from: Position,
    pub to: Position,
    pub missile: u16,
    pub source: EffectSource,
}

/// Someone says something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Speech {
    /// Tells it apart from everything else that was said, to report it.
    pub number: u32,
    pub who: String,
    pub level: u16,
    pub mode: u8,
    /// Where, when it is said in the open.
    pub at: Option<Position>,
    pub channel: Option<u16>,
    pub text: String,
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn creature_news(&mut self, code: u8) -> Result<Message> {
        let input = &mut self.input;
        let id = input.u32()?;
        let news = match code {
            0x8B => input.creature_part()?,
            0x8C => News::Health(input.u8()?),
            0x8D => News::Light { level: input.u8()?, color: input.u8()? },
            0x8E => News::Outfit(input.outfit()?),
            0x8F => News::Speed { base: input.u16()?, now: input.u16()? },
            0x90 => News::Skull(input.u8()?),
            0x91 => News::Shield(input.u8()?),
            0x92 => News::Blocks(input.flag()?),
            0x93 => {
                const STAYS: u8 = 2;
                News::Frame { stays: input.u8()? == STAYS, color: input.u8()? }
            }
            _ => News::Kind(input.kind_code()?),
        };
        Ok(Message::Creature { id, news })
    }
}

impl Input<'_> {
    fn creature_part(&mut self) -> Result<News> {
        Ok(match self.u8()? {
            0 => {
                let how = self.u16()?;
                News::Whole(Box::new(self.creature(how)?))
            }
            0x0B => News::Mana(self.u8()?),
            0x0C => News::IsNear(self.flag()?),
            0x0D => News::Vocation(self.u8()?),
            0x0E => News::Icons(self.icons()?),
            0x0F => News::Echo(self.echo()?),
            value => return Err(MessageProblem::Value { what: "a part of a creature", value: value.into() }),
        })
    }

    /// One message can have many, on tiles counted from the first.
    pub(super) fn effects(&mut self) -> Result<Vec<Effect>> {
        /// Tiles in a line, when counting them.
        const LINE: i32 = 18;
        let first = self.position()?;
        let outside = MessageProblem::Value { what: "the tile of an effect", value: 0 };
        let (mut at, mut steps, mut wait) = (first, 0, 0);
        let mut effects = Vec::new();
        loop {
            match self.u8()? {
                0 => return Ok(effects),
                1 => {
                    steps += i32::from(self.u8()?);
                    at = first.moved(steps % LINE, steps / LINE, 0).ok_or(outside)?;
                }
                2 => wait = self.u16()?,
                3 => {
                    let effect = self.u16()?;
                    let source = EffectSource::of(self.u8()?);
                    effects.push(Effect::Shown { at, effect, wait: std::mem::take(&mut wait), source });
                }
                kind @ (4 | 5) => {
                    let missile = self.u16()?;
                    let [x, y] = [self.u8()?, self.u8()?].map(|distance| i32::from(distance.cast_signed()));
                    let source = EffectSource::of(self.u8()?);
                    let other = at.moved(x, y, 0).ok_or(outside)?;
                    let (from, to) = if kind == 4 { (at, other) } else { (other, at) };
                    effects.push(Effect::Flies(Trail { from, to, missile, source }));
                }
                kind @ (6 | 7) => {
                    // ASSUMED(15.40): 1 and 2 are the hit and what comes with it, from their names in the official.
                    let is_late = kind == 7 && matches!(self.u8()?, 1 | 2);
                    let source = SoundSource::of(self.u8()?);
                    effects.push(Effect::Sound { at, sound: self.u16()?, source, is_late });
                }
                value => return Err(MessageProblem::Value { what: "the kind of an effect", value: value.into() }),
            }
        }
    }

    pub(super) fn speech(&mut self) -> Result<Speech> {
        let (number, who) = (self.u32()?, self.text()?);
        // Whether the character was sold lately.
        self.flag()?;
        let (level, mode) = (self.u16()?, self.u8()?);
        let (mut at, mut channel) = (None, None);
        match mode {
            1..=3 | 9 | 10 | 36 | 37 | 52 => at = Some(self.position()?),
            7 | 8 | 14 => channel = Some(self.u16()?),
            4 | 13 => {}
            value => return Err(MessageProblem::Value { what: "the mode of a speech", value: value.into() }),
        }
        Ok(Speech { number, who, level, mode, at, channel, text: self.text()? })
    }

    pub(super) fn game_text(&mut self) -> Result<Message> {
        let mode = self.u8()?;
        match mode {
            // Damage, with a second amount that the mana shield took or that is of another element.
            23 | 24 | 27 => {
                let at = self.position()?;
                let first = (self.u32()?.into(), self.u8()?);
                let second = (self.u32()?.into(), self.u8()?);
                Ok(Message::Amount { mode, at, amounts: [first, second], text: self.text()? })
            }
            // Healing and mana.
            25 | 28 | 43 => {
                let (at, amount) = (self.position()?, (self.u32()?.into(), self.u8()?));
                Ok(Message::Amount { mode, at, amounts: [amount, (0, 0)], text: self.text()? })
            }
            // Experience.
            26 | 29 => {
                let (at, amount) = (self.position()?, (self.u64()?, self.u8()?));
                Ok(Message::Amount { mode, at, amounts: [amount, (0, 0)], text: self.text()? })
            }
            // Guild and party, with their channel.
            33..=35 => Ok(Message::Text { mode, channel: Some(self.u16()?), text: self.text()? }),
            17..=22 | 30..=32 | 38 | 39 | 42 | 44 | 48..=50 => {
                Ok(Message::Text { mode, channel: None, text: self.text()? })
            }
            value => Err(MessageProblem::Value { what: "the mode of a text", value: value.into() }),
        }
    }
}
