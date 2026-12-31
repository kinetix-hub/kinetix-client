// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Messages that no part of the client uses yet. They are read to the end because the next one comes right after. When
//! one starts to be used it leaves this file.

use super::layout::Part;
use super::{ItemTypes, MessageProblem, Messages, Result, windows};
use crate::bytes::Input;

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn later(&mut self, code: u8) -> Result<()> {
        let input = &mut self.input;
        match code {
            // Asks what to train while away.
            0x1B => {}
            // Alive or not: these come alone and are answered before this.
            0x1D | 0x1E => {}
            // Death: what it cost, only when something was lost, and whether it can be undone.
            0x28 => match input.u8()? {
                0 => input.skip(2)?,
                _ => input.skip(1)?,
            },
            // Supply stash.
            0x29 => input.list(6)?,
            // Weapon in use.
            0x5C => input.skip(7)?,
            // Celebrates something, or takes a picture of it.
            0x75 => input.event()?,
            // Gift of life.
            0x5E => input.skip(11)?,
            0x5A => input.calendar()?,
            0x86 => input.forge_prices()?,
            0x9C => input.skip(3)?,
            0xA8 => input.skip(7)?,
            0xAF => input.skip(16)?,
            0xB7 => input.skip(7)?,
            0x1A | 0xB8 | 0xDE => input.skip(1)?,
            // A mark of the tutorial.
            0xDC => input.skip(1)?,
            // A warning of the game.
            0x15 => {
                input.text()?;
            }
            // Music and sounds.
            0x85 => input.skip(3)?,
            // Bosses that still have to be waited for.
            0xBD => input.list(12)?,
            // A creature, or a boss, of which something new is known.
            0xD9 => input.skip(2)?,
            0xE6 => input.skip(4)?,
            0xFA => input.dialog()?,
            0x19 | 0x2A => input.skip(2)?,
            // Followed creatures or bosses.
            0xB9 => {
                input.skip(1)?;
                let count = input.u8()?;
                input.skip(usize::from(count) * 13)?;
            }
            0xC0 => {
                input.skip(1)?;
                let count = input.u8()?;
                input.skip(usize::from(count) * 5)?;
            }
            0xC8 => input.wardrobe()?,
            0xC6 => {
                input.skip(10)?;
                let own = input.u8()?;
                input.skip(usize::from(own) * 4)?;
                let auctioned = input.u16()?;
                input.skip(usize::from(auctioned) * 4)?;
            }
            0xCA => {
                input.skip(6)?;
                for _ in 0..4 {
                    for _ in 0..input.u16()? {
                        input.text()?;
                    }
                }
            }
            0xCD => self.market_prices()?,
            // Friends.
            0xD2 => {
                input.skip(4)?;
                input.text()?;
                input.text()?;
                input.skip(6)?;
                let groups = input.u8()?;
                input.skip(groups.into())?;
            }
            0xD3 => input.skip(5)?,
            // Missions that are followed.
            0xD0 => {
                // All of them, after how many more there can be, or only one that changed.
                let count = if input.flag()? {
                    input.skip(1)?;
                    input.u8()?
                } else {
                    1
                };
                for _ in 0..count {
                    input.skip(4)?;
                    for _ in 0..3 {
                        input.text()?;
                    }
                }
            }
            // What the hunt analyser counts: the monster that died, supplies, and damage or healing.
            0xD1 => {
                input.quarry()?;
                for _ in 0..input.u8()? {
                    self.item()?;
                }
            }
            0xCE => input.skip(2)?,
            0xCC => match input.u8()? {
                0 => input.skip(4)?,
                1 => input.skip(9)?,
                2 => {
                    input.skip(5)?;
                    input.text()?;
                }
                value => return Err(MessageProblem::Value { what: "the kind of a hit", value: value.into() }),
            },
            // Something for scripts, which only our server sends.
            0x32 => {
                input.skip(1)?;
                input.text()?;
            }
            0x77 => input.skip(5)?,
            0xD4 => {
                for _ in 0..input.u8()? {
                    input.skip(1)?;
                    input.text()?;
                    input.skip(1)?;
                }
                input.skip(1)?;
            }
            0xE7 => input.skip(3)?,
            0xE8 => input.prey()?,
            0xE9 => input.skip(6)?,
            // How much there is of something. A few kinds are short.
            0xEE => match input.u8()? {
                0x1E..=0x21 | 0x3C | 0x50 | 0x56 | 0x57 | 0x58..=0x5A => input.skip(4)?,
                _ => input.skip(8)?,
            },
            // Coins: being counted, and counted.
            0xF2 => input.skip(1)?,
            0xDF => input.skip(13)?,
            0xD7 => self.beast()?,
            0xDA => {
                // The page, and why there is nothing to see in it.
                let page = input.u8()?;
                if !input.flag()? {
                    self.pass(windows::profile(page))?;
                }
            }
            0xC7 => {
                for _ in 0..input.u16()? {
                    input.house()?;
                }
            }
            // What came of something done in a window, some with a number.
            0xED => {
                let outcome = input.u8()?;
                input.text()?;
                input.skip(match outcome {
                    0x50 => 4,
                    0x5A => 1,
                    _ => 0,
                })?;
            }
            0xFC => self.store_page()?,
            0x63 => {
                let size = input.u32()?;
                input.skip(size as usize)?;
            }
            _ => self.pass(windows::layout(code).ok_or(MessageProblem::Unknown)?)?,
        }
        Ok(())
    }

    /// A creature of the bestiary: the more of them fell, the more is told.
    fn beast(&mut self) -> Result<()> {
        self.input.skip(2)?;
        self.input.text()?;
        let stage = self.input.u8()?;
        self.input.skip(15)?;
        if stage == 0 {
            return Ok(());
        }
        self.input.skip(2)?;
        for _loot in 0..self.input.u8()? {
            let is_known = self.input.u16()? != 0;
            self.input.skip(2)?;
            if is_known {
                self.pass(&[Part::Text, Part::Bytes(1)])?;
            }
        }
        if stage > 1 {
            self.input.skip(21)?;
        }
        if stage > 2 {
            self.pass(&[Part::Few(&[Part::Bytes(3)]), Part::Many(&[Part::Text])])?;
        }
        Ok(())
    }

    fn store_page(&mut self) -> Result<()> {
        let title = self.input.text()?;
        self.pass(windows::STORE_PRODUCTS)?;
        // The official client also knows these two pages by their names.
        self.pass(match title.as_str() {
            "Home" => windows::STORE_BANNERS,
            "Search" => &[Part::Bytes(1)],
            _ => &[],
        })
    }

    fn market_prices(&mut self) -> Result<()> {
        self.pass(&[Part::Many(&[Part::Ware, Part::Bytes(8)])])
    }
}

impl Input<'_> {
    fn skip(&mut self, count: usize) -> Result<()> {
        self.take(count)?;
        Ok(())
    }

    /// A house of the Cyclopedia, and what goes on with it.
    fn house(&mut self) -> Result<()> {
        self.skip(5)?;
        match self.u8()? {
            // For sale: the best bid, if there is one, and the limit of the player's own.
            0 => {
                let has_bid = !self.text()?.is_empty();
                let has_limit = self.flag()?;
                self.skip(1 + if has_bid { 12 } else { 0 } + if has_limit { 8 } else { 0 })
            }
            // Of someone, who may be giving it to another player or leaving it.
            state @ 2..=4 => {
                self.text()?;
                self.skip(4)?;
                let is_own = self.flag()?;
                self.skip(if is_own { 2 } else { 0 })?;
                match state {
                    3 => {
                        self.skip(4)?;
                        self.text()?;
                        self.skip(9)?;
                        let is_receiver = self.flag()?;
                        self.skip(if is_receiver { 2 } else { 0 })?;
                    }
                    4 => self.skip(4)?,
                    _ => return Ok(()),
                }
                self.skip(is_own.into())
            }
            _ => Ok(()),
        }
    }

    /// A list whose items have this many bytes.
    fn list(&mut self, size: usize) -> Result<()> {
        let count = self.u16()?;
        self.skip(usize::from(count) * size)
    }

    /// A question with buttons and choices, each with its number.
    fn dialog(&mut self) -> Result<()> {
        self.skip(4)?;
        self.text()?;
        self.text()?;
        for _buttons_then_choices in 0..2 {
            for _ in 0..self.u8()? {
                self.text()?;
                self.skip(1)?;
            }
        }
        // The buttons of two keys, and whether it comes before other windows.
        self.skip(3)
    }

    fn event(&mut self) -> Result<()> {
        // What comes before a text, if there is one, and after it.
        let (before, after) = match self.u8()? {
            1 => return self.skip(1),
            4 | 11 | 12 | 15 | 16 => return self.skip(2),
            5..=7 => return self.skip(3),
            13 => return self.skip(4),
            14 => return self.skip(6),
            2 | 3 => (0, 0),
            8 => (0, 1),
            9 => (2, 1),
            10 => (2, 0),
            value => return Err(MessageProblem::Value { what: "the kind of an event", value: value.into() }),
        };
        self.skip(before)?;
        self.text()?;
        self.skip(after)
    }

    /// What the map of the Cyclopedia shows. The first kind, a mark, was already read.
    pub(super) fn world_map(&mut self, kind: u8) -> Result<()> {
        const POSITION: usize = 5;
        match kind {
            // Areas, and the parts that were discovered and that can be.
            1 => {
                self.list(4)?;
                self.list(2)?;
                self.list(2)
            }
            2 => self.skip(POSITION + 1),
            3 | 4 | 8 => self.skip(3),
            5 => {
                self.skip(4)?;
                let points = self.u8()?;
                self.skip(usize::from(points) * (POSITION + 1))
            }
            6 => {
                self.skip(POSITION)?;
                let parts = self.u8()?;
                self.skip(usize::from(parts) * 2)
            }
            7 => {
                for _part in 0..self.u8()? {
                    self.skip(2)?;
                    let creatures = self.u8()?;
                    self.skip(usize::from(creatures) * 4)?;
                }
                Ok(())
            }
            9 => {
                self.skip(8)?;
                let areas = self.u8()?;
                self.skip(usize::from(areas) * 11)
            }
            10 | 11 => self.skip(2),
            value => Err(MessageProblem::Value { what: "the kind of a map message", value: value.into() }),
        }
    }

    fn forge_prices(&mut self) -> Result<()> {
        for _class in 0..self.u8()? {
            self.skip(1)?;
            let tiers = self.u8()?;
            self.skip(usize::from(tiers) * 9)?;
        }
        // Cores, and gold for the two kinds of convergence.
        for size in [2, 9, 9] {
            let tiers = self.u8()?;
            self.skip(usize::from(tiers) * size)?;
        }
        self.skip(1)
    }

    /// The window where the player chooses how to look.
    fn wardrobe(&mut self) -> Result<()> {
        if self.u16()? != 0 {
            self.skip(5)?;
        }
        // Mount with its colors, and familiar.
        self.skip(2 + 4 + 2)?;
        // Outfits, which have addons, mounts and familiars.
        for addons in [1, 0, 0] {
            for _ in 0..self.u16()? {
                self.skip(2)?;
                self.text()?;
                self.skip(addons)?;
                let is_sold = self.u8()? == 1;
                self.skip(if is_sold { 4 } else { 0 })?;
            }
        }
        let used_for = self.u8()?;
        // Whether the player rides.
        self.skip(1)?;
        match used_for {
            0 => self.skip(1)?,
            3 => self.skip(4)?,
            4 => self.list(4)?,
            // A podium: what goes together, where it is, which one it is and what it shows.
            5 => {
                self.list(4)?;
                self.skip(5 + 3 + 3)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn calendar(&mut self) -> Result<()> {
        self.skip(3)?;
        for _day in 0..self.u8()? {
            for _gift in 0..self.u8()? {
                self.skip(5)?;
                self.text()?;
                self.skip(1)?;
            }
            self.skip(3)?;
            if self.flag()? {
                self.skip(4)?;
            }
        }
        Ok(())
    }

    fn prey(&mut self) -> Result<()> {
        const BONUS: usize = 4;
        self.skip(1)?;
        match self.u8()? {
            0 => self.skip(1)?,
            1 => {}
            2 => {
                self.quarry()?;
                self.skip(BONUS + 2)?;
            }
            state @ (3 | 4) => {
                self.skip(if state == 4 { BONUS } else { 0 })?;
                for _ in 0..self.u8()? {
                    self.quarry()?;
                }
            }
            5 => self.list(2)?,
            value => return Err(MessageProblem::Value { what: "the state of a prey", value: value.into() }),
        }
        self.skip(5)
    }

    fn quarry(&mut self) -> Result<()> {
        self.text()?;
        self.figure()?;
        Ok(())
    }
}
