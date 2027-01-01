// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the message ends {missing} bytes too early")]
pub struct ReadError {
    pub missing: usize,
}

/// What is left to read of a message. Numbers are little-endian and texts are Latin-1.
#[derive(Debug, Clone)]
pub struct Input<'a>(&'a [u8]);

impl<'a> Input<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    pub fn left(&self) -> &'a [u8] {
        self.0
    }

    pub fn take(&mut self, count: usize) -> Result<&'a [u8], ReadError> {
        let missing = count.saturating_sub(self.0.len());
        let (taken, left) = self.0.split_at_checked(count).ok_or(ReadError { missing })?;
        self.0 = left;
        Ok(taken)
    }

    fn number<const SIZE: usize>(&mut self) -> Result<[u8; SIZE], ReadError> {
        let mut number = [0; SIZE];
        number.copy_from_slice(self.take(SIZE)?);
        Ok(number)
    }

    pub fn u8(&mut self) -> Result<u8, ReadError> {
        self.number().map(u8::from_le_bytes)
    }

    pub fn u16(&mut self) -> Result<u16, ReadError> {
        self.number().map(u16::from_le_bytes)
    }

    pub fn u32(&mut self) -> Result<u32, ReadError> {
        self.number().map(u32::from_le_bytes)
    }

    pub fn u64(&mut self) -> Result<u64, ReadError> {
        self.number().map(u64::from_le_bytes)
    }

    pub fn flag(&mut self) -> Result<bool, ReadError> {
        self.u8().map(|value| value != 0)
    }

    pub fn text(&mut self) -> Result<String, ReadError> {
        let length = self.u16()?;
        Ok(self.take(length.into())?.iter().map(|&letter| char::from(letter)).collect())
    }

    /// A number with a fraction: how many decimals, and the digits moved up so that they are never negative.
    pub fn decimal(&mut self) -> Result<f64, ReadError> {
        let places = self.u8()?;
        let digits = i64::from(self.u32()?) - i64::from(i32::MAX);
        Ok(digits as f64 / 10f64.powi(places.into()))
    }
}

/// A message being written.
#[derive(Debug, Default)]
pub struct Output(Vec<u8>);

impl Output {
    pub fn u8(mut self, value: u8) -> Self {
        self.0.push(value);
        self
    }

    pub fn u16(self, value: u16) -> Self {
        self.bytes(&value.to_le_bytes())
    }

    pub fn u32(self, value: u32) -> Self {
        self.bytes(&value.to_le_bytes())
    }

    pub fn u64(self, value: u64) -> Self {
        self.bytes(&value.to_le_bytes())
    }

    pub fn bytes(mut self, bytes: &[u8]) -> Self {
        self.0.extend_from_slice(bytes);
        self
    }

    /// Letters that Latin-1 does not have become '?', and what passes the largest length is cut.
    pub fn text(self, text: &str) -> Self {
        let mut letters: Vec<u8> = text.chars().map(|letter| u8::try_from(letter).unwrap_or(b'?')).collect();
        letters.truncate(u16::MAX.into());
        self.u16(letters.len() as u16).bytes(&letters)
    }

    pub fn done(self) -> Vec<u8> {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_latin_1() {
        let bytes = Output::default().text("Olá €").done();
        assert_eq!(bytes, [5, 0, b'O', b'l', 0xE1, b' ', b'?']);
        assert_eq!(Input::new(&bytes).text().unwrap(), "Olá ?");
    }

    #[test]
    fn a_text_longer_than_the_message_is_refused() {
        assert_eq!(Input::new(&[9, 0, b'a']).text(), Err(ReadError { missing: 8 }));
    }

    #[test]
    fn decimals_can_be_negative() {
        let mut input = Input::new(&[3, 0xFF, 0xFF, 0xFF, 0x7F, 3, 0x7D, 0xD5, 0xB6, 0x7F]);
        assert_eq!(input.decimal(), Ok(0.0));
        assert!((input.decimal().unwrap() + 4795.010).abs() < 0.001);
    }
}
