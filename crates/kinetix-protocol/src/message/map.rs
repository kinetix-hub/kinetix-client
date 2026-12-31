// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::{GROUND_FLOOR, Position, View};

use super::{ItemTypes, Message, MessageProblem, Messages, Result, Thing, Tile};

/// From here on a number is not a thing: its low half is how many tiles are missing after this one.
const NO_THING: u16 = 0xFF00;

/// Tiles around the player, the same ones on every floor that is seen.
pub struct Area {
    center: Position,
    left: i32,
    top: i32,
    columns: i32,
    lines: i32,
}

impl Area {
    pub fn whole(center: Position) -> Self {
        Self { center, left: View::LEFT, top: View::TOP, columns: View::COLUMNS, lines: View::LINES }
    }

    /// In the order they come: floor by floor and column by column. `None` outside the world.
    fn positions(&self) -> impl Iterator<Item = Option<Position>> {
        let center = self.center;
        let (columns, lines) = (self.left..self.left + self.columns, self.top..self.top + self.lines);
        floors(center).flat_map(move |z| {
            let shift = View { center }.shift(z);
            let lines = lines.clone();
            columns
                .clone()
                .flat_map(move |x| lines.clone().map(move |y| Position { z, ..center }.moved(x + shift, y + shift, 0)))
        })
    }
}

/// From the ground up on the surface; from the highest down when underground.
fn floors(center: Position) -> impl Iterator<Item = u8> {
    let (highest, lowest) = View { center }.floors();
    (highest..=lowest).map(move |floor| if center.z > GROUND_FLOOR { floor } else { lowest - floor })
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn edge(&mut self, code: u8) -> Result<Message> {
        let center = self.reader.center.ok_or(MessageProblem::NoMap)?;
        let (x, y) = match code {
            0x65 => (0, -1),
            0x66 => (1, 0),
            0x67 => (0, 1),
            _ => (-1, 0),
        };
        let outside = MessageProblem::Value { what: "a step", value: code.into() };
        let center = center.moved(x, y, 0).ok_or(outside)?;
        self.reader.center = Some(center);
        let whole = Area::whole(center);
        let area = match code {
            0x65 => Area { lines: 1, ..whole },
            0x66 => Area { left: whole.left + View::COLUMNS - 1, columns: 1, ..whole },
            0x67 => Area { top: whole.top + View::LINES - 1, lines: 1, ..whole },
            _ => Area { columns: 1, ..whole },
        };
        Ok(Message::Edge { center, tiles: self.area(area)? })
    }

    pub(super) fn area(&mut self, area: Area) -> Result<Vec<Tile>> {
        let mut missing = 0;
        let mut tiles = Vec::new();
        for at in area.positions() {
            let things = if missing > 0 {
                missing -= 1;
                Vec::new()
            } else {
                let (things, after) = self.tile()?;
                missing = after;
                things
            };
            match at {
                Some(at) => tiles.push(Tile { at, things }),
                None if things.is_empty() => {}
                None => return Err(MessageProblem::Value { what: "a tile", value: 0 }),
            }
        }
        // More than there are would be of another message.
        match missing {
            0 => Ok(tiles),
            value => Err(MessageProblem::Value { what: "the missing tiles", value }),
        }
    }

    /// Also returns how many of the next tiles are missing.
    pub(super) fn tile(&mut self) -> Result<(Vec<Thing>, u16)> {
        let mut things = Vec::new();
        loop {
            let ahead = self.input.clone().u16()?;
            if ahead >= NO_THING {
                self.input.u16()?;
                return Ok((things, ahead - NO_THING));
            }
            things.push(self.thing()?);
        }
    }
}
