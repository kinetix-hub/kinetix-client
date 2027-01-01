// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The protobuf format, only as much as the files of the game use. Fields nobody asked for are skipped without
//! copying anything.

type Result<T> = std::result::Result<T, &'static str>;

const CUT: &str = "the file ends too soon";

#[derive(Debug, Clone, Copy)]
pub enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    Float(f32),
    Double(f64),
}

impl<'a> Field<'a> {
    pub fn number(self) -> Result<u32> {
        match self {
            Self::Number(number) => u32::try_from(number).map_err(|_| "a number is too large"),
            _ => Err("expected a number"),
        }
    }

    /// A number that must fit in a smaller type.
    pub fn small<T: TryFrom<u32>>(self) -> Result<T> {
        T::try_from(self.number()?).map_err(|_| "a number is too large")
    }

    pub fn float(self) -> Result<f32> {
        match self {
            Self::Float(number) => Ok(number),
            Self::Double(number) => Ok(number as f32),
            _ => Err("expected a number with a fraction"),
        }
    }

    pub fn text(self) -> Result<&'a str> {
        match self {
            Self::Bytes(bytes) => std::str::from_utf8(bytes).map_err(|_| "a text cannot be read"),
            _ => Err("expected a text"),
        }
    }

    pub fn bytes(self) -> Result<&'a [u8]> {
        match self {
            Self::Bytes(bytes) => Ok(bytes),
            _ => Err("expected a group of fields"),
        }
    }

    pub fn is_true(self) -> bool {
        matches!(self, Self::Number(number) if number != 0)
    }

    pub fn message(self) -> Result<Fields<'a>> {
        Ok(Fields { rest: self.bytes()? })
    }

    /// A repeated number, written one by one or all together.
    pub fn numbers(self, list: &mut Vec<u32>) -> Result<()> {
        match self {
            Self::Bytes(bytes) => {
                let mut rest = Fields { rest: bytes };
                while !rest.rest.is_empty() {
                    list.push(Self::Number(rest.varint()?).number()?);
                }
            }
            one => list.push(one.number()?),
        }
        Ok(())
    }
}

/// The fields of a message, in the order of the file.
pub struct Fields<'a> {
    rest: &'a [u8],
}

impl<'a> Fields<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }

    pub fn next_field(&mut self) -> Result<Option<(u32, Field<'a>)>> {
        if self.rest.is_empty() {
            return Ok(None);
        }
        let key = self.varint()?;
        let field = match key & 7 {
            0 => Field::Number(self.varint()?),
            1 => Field::Double(f64::from_le_bytes(self.take(8)?.try_into().map_err(|_| CUT)?)),
            2 => {
                let size = usize::try_from(self.varint()?).map_err(|_| CUT)?;
                Field::Bytes(self.take(size)?)
            }
            5 => Field::Float(f32::from_le_bytes(self.take(4)?.try_into().map_err(|_| CUT)?)),
            _ => return Err("unknown kind of field"),
        };
        Ok(Some((u32::try_from(key >> 3).map_err(|_| "unknown field")?, field)))
    }

    fn take(&mut self, size: usize) -> Result<&'a [u8]> {
        let (taken, rest) = self.rest.split_at_checked(size).ok_or(CUT)?;
        self.rest = rest;
        Ok(taken)
    }

    fn varint(&mut self) -> Result<u64> {
        let mut number = 0;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.rest.split_first().ok_or(CUT)?;
            self.rest = rest;
            number |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Ok(number);
            }
        }
        Err("a number has no end")
    }
}
