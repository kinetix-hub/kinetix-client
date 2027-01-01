// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The creatures that a character chose as its prey, and what it has against them.

use super::{Message, MessageProblem, Outfit, Result};
use crate::bytes::Input;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quarry {
    pub name: String,
    pub outfit: Outfit,
}

/// 0 is more damage, 1 less damage taken, 2 more experience and 3 more loot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreyBonus {
    pub kind: u8,
    pub percent: u16,
    pub stars: u8,
}

/// Who is being chosen keeps the bonus that there was, if there was one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreyState {
    Locked {
        /// It opens only with the store, and not also with Premium.
        only_store: bool,
    },
    Inactive,
    Active {
        quarry: Quarry,
        bonus: PreyBonus,
        /// Seconds of hunting.
        left: u16,
    },
    Choosing {
        bonus: Option<PreyBonus>,
        from: Vec<Quarry>,
    },
    ChoosingAny {
        bonus: Option<PreyBonus>,
        races: Vec<u16>,
    },
}

/// What happens by itself when the time of a prey ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreyRenewal {
    #[default]
    None,
    /// Another bonus.
    Bonus,
    /// The same creature and the same bonus.
    Lock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prey {
    pub slot: u8,
    pub state: PreyState,
    /// Seconds until a new list costs nothing.
    pub free_in: u32,
    pub renewal: PreyRenewal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreyNews {
    Slot(Prey),
    Left {
        slot: u8,
        seconds: u16,
    },
    Prices {
        /// In gold, for a list of creatures.
        list: u32,
        /// In wildcards, for another bonus and for any creature.
        bonus: u8,
        any: u8,
    },
}

impl PreyRenewal {
    pub(crate) fn number(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Bonus => 1,
            Self::Lock => 2,
        }
    }
}

impl Input<'_> {
    pub(super) fn preys(&mut self, code: u8) -> Result<Message> {
        Ok(Message::Prey(Box::new(match code {
            0xE7 => PreyNews::Left { slot: self.u8()?, seconds: self.u16()? },
            0xE8 => PreyNews::Slot(self.prey()?),
            _ => PreyNews::Prices { list: self.u32()?, bonus: self.u8()?, any: self.u8()? },
        })))
    }

    fn prey(&mut self) -> Result<Prey> {
        let slot = self.u8()?;
        let state = match self.u8()? {
            0 => PreyState::Locked { only_store: self.u8()? != 0 },
            1 => PreyState::Inactive,
            2 => PreyState::Active { quarry: self.quarry()?, bonus: self.prey_bonus()?, left: self.u16()? },
            state @ (3 | 4) => {
                let bonus = if state == 4 { Some(self.prey_bonus()?) } else { None };
                let from = (0..self.u8()?).map(|_| self.quarry()).collect::<Result<_>>()?;
                PreyState::Choosing { bonus, from }
            }
            state @ (5 | 6) => {
                let bonus = if state == 6 { Some(self.prey_bonus()?) } else { None };
                let races = (0..self.u16()?).map(|_| Ok(self.u16()?)).collect::<Result<_>>()?;
                PreyState::ChoosingAny { bonus, races }
            }
            value => return Err(MessageProblem::Value { what: "the state of a prey", value: value.into() }),
        };
        let free_in = self.u32()?;
        let renewal = match self.u8()? {
            0 => PreyRenewal::None,
            1 => PreyRenewal::Bonus,
            2 => PreyRenewal::Lock,
            value => return Err(MessageProblem::Value { what: "how a prey goes on", value: value.into() }),
        };
        Ok(Prey { slot, state, free_in, renewal })
    }

    fn quarry(&mut self) -> Result<Quarry> {
        Ok(Quarry { name: self.text()?, outfit: self.figure()? })
    }

    fn prey_bonus(&mut self) -> Result<PreyBonus> {
        Ok(PreyBonus { kind: self.u8()?, percent: self.u16()?, stars: self.u8()? })
    }
}
