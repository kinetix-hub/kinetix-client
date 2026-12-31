// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How a message travels:
//!
//! `u16 blocks | u32 mark | u8 filling | message | filling`
//!
//! `blocks` counts the groups of 8 bytes after the mark. In the first message, from the server, the mark is a checksum.
//! After the login it is the number of the message and the blocks are hidden with the key of the session.

use thiserror::Error;

use crate::xtea::Key;

const BLOCK: usize = 8;
const MARK: usize = 4;
/// The largest message that is sent. The client only sends short ones.
const MOST_SENT: usize = 32 * 1024;
/// This bit of the number says that the message is compressed.
const COMPRESSED: u32 = 1 << 31;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BodyError {
    #[error("the size of the message is wrong")]
    Size,
    #[error("the message was damaged on the way")]
    Checksum,
    #[error("message {got} came when {expected} was expected")]
    Number { expected: u32, got: u32 },
    // ASSUMED(15.40): the official server compresses with deflate; ours never does, so there is nothing to test with.
    #[error("the message is compressed, which this client does not read yet")]
    Compressed,
}

/// How many bytes come after the first two of a message: never more than 512 KB.
pub fn body_size(blocks: [u8; 2]) -> usize {
    MARK + BLOCK * usize::from(u16::from_le_bytes(blocks))
}

/// Opens the first message of the server, which is not hidden.
pub fn open_first(body: &[u8]) -> Result<&[u8], BodyError> {
    let (mark, blocks) = body.split_first_chunk().ok_or(BodyError::Size)?;
    if u32::from_le_bytes(*mark) != checksum(blocks) {
        return Err(BodyError::Checksum);
    }
    without_filling(blocks)
}

/// Closes the login. It is number 0, and only its secret part is hidden.
/// ASSUMED(15.40): the number instead of a checksum was seen in OTClient, not in the official client.
pub fn seal_login(message: &[u8]) -> Result<Vec<u8>, BodyError> {
    Ok(with_mark(0, &with_filling(message)?))
}

/// Closes what is sent after the login.
#[derive(Debug)]
pub struct Sending {
    key: Key,
    number: u32,
}

impl Sending {
    pub fn new(key: Key) -> Self {
        Self { key, number: 0 }
    }

    pub fn seal(&mut self, message: &[u8]) -> Result<Vec<u8>, BodyError> {
        let mut blocks = with_filling(message)?;
        self.key.hide(&mut blocks);
        self.number = after(self.number);
        Ok(with_mark(self.number, &blocks))
    }
}

/// Opens what comes after the login.
#[derive(Debug)]
pub struct Receiving {
    key: Key,
    number: u32,
}

impl Receiving {
    pub fn new(key: Key) -> Self {
        Self { key, number: 0 }
    }

    /// The bytes are changed in place.
    pub fn open<'a>(&mut self, body: &'a mut [u8]) -> Result<&'a [u8], BodyError> {
        let (mark, blocks) = body.split_first_chunk_mut().ok_or(BodyError::Size)?;
        let (mark, expected) = (u32::from_le_bytes(*mark), after(self.number));
        let got = mark & !COMPRESSED;
        if got != expected {
            return Err(BodyError::Number { expected, got });
        }
        self.number = expected;
        if mark != got {
            return Err(BodyError::Compressed);
        }
        if !blocks.len().is_multiple_of(BLOCK) {
            return Err(BodyError::Size);
        }
        self.key.show(blocks);
        without_filling(blocks)
    }
}

/// The highest bit has another use, so the numbers start again before it.
fn after(number: u32) -> u32 {
    if number >= COMPRESSED - 1 { 1 } else { number + 1 }
}

fn with_filling(message: &[u8]) -> Result<Vec<u8>, BodyError> {
    if message.is_empty() || message.len() > MOST_SENT {
        return Err(BodyError::Size);
    }
    let size = (message.len() + 1).next_multiple_of(BLOCK);
    let mut blocks = Vec::with_capacity(size);
    blocks.push((size - message.len() - 1) as u8);
    blocks.extend_from_slice(message);
    blocks.resize(size, 0);
    Ok(blocks)
}

fn without_filling(blocks: &[u8]) -> Result<&[u8], BodyError> {
    let (&filling, message) = blocks.split_first().ok_or(BodyError::Size)?;
    let size = message.len().checked_sub(filling.into()).filter(|&size| size > 0);
    size.and_then(|size| message.get(..size)).ok_or(BodyError::Size)
}

fn with_mark(mark: u32, blocks: &[u8]) -> Vec<u8> {
    let count = (blocks.len() / BLOCK) as u16;
    [&count.to_le_bytes()[..], &mark.to_le_bytes(), blocks].concat()
}

/// Adler-32.
fn checksum(bytes: &[u8]) -> u32 {
    const PRIME: u32 = 65_521;
    let (mut low, mut high) = (1, 0);
    for &byte in bytes {
        low = (low + u32::from(byte)) % PRIME;
        high = (high + low) % PRIME;
    }
    high << 16 | low
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> Key {
        Key::new(*b"0123456789abcdef")
    }

    #[test]
    fn the_checksum_is_adler_32() {
        assert_eq!(checksum(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn what_is_sealed_opens_in_order_and_only_once() {
        let (mut sending, mut receiving) = (Sending::new(key()), Receiving::new(key()));
        for size in 1..40 {
            let message = vec![size; size.into()];
            let sealed = sending.seal(&message).unwrap();
            assert_eq!(body_size([sealed[0], sealed[1]]), sealed.len() - 2);
            assert_eq!(receiving.open(&mut sealed[2..].to_vec()).unwrap(), message);
            let expected = u32::from(size) + 1;
            let again = receiving.open(&mut sealed[2..].to_vec()).map(<[u8]>::to_vec);
            assert_eq!(again, Err(BodyError::Number { expected, got: expected - 1 }));
        }
    }

    #[test]
    fn numbers_start_again_before_the_highest_bit() {
        assert_eq!((after(0), after(COMPRESSED - 2), after(COMPRESSED - 1)), (1, COMPRESSED - 1, 1));
    }

    #[test]
    fn a_compressed_message_is_said_to_be_so() {
        let mut body = [1, 0, 0, 0x80, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(Receiving::new(key()).open(&mut body), Err(BodyError::Compressed));
    }

    #[test]
    fn damaged_messages_are_refused() {
        // Filling of 2 and the message 1f 01 02 03 04 05, as the server writes its challenge.
        let blocks = [1, 0x1F, 1, 2, 3, 4, 5, 0];
        let mut first = [checksum(&blocks).to_le_bytes().to_vec(), blocks.to_vec()].concat();
        assert_eq!(open_first(&first), Ok(&[0x1F, 1, 2, 3, 4, 5][..]));
        first[7] ^= 1;
        assert_eq!(open_first(&first), Err(BodyError::Checksum));
        let blocks = [200, 1, 2, 3, 4, 5, 6, 7];
        assert_eq!(without_filling(&blocks), Err(BodyError::Size));
        assert!(Sending::new(key()).seal(&[]).is_err());
        assert!(Sending::new(key()).seal(&vec![0; MOST_SENT + 1]).is_err());
    }

    /// Bytes that look random but are the same in every run.
    #[test]
    fn no_bytes_can_break_it() {
        let mut seed = 1u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        };
        for _ in 0..20_000 {
            let mut body: Vec<u8> = (0..next() % 64).map(|_| next()).collect();
            let _ = open_first(&body);
            // Half of them with the right number, or none would get past it.
            if let Some(mark) = body.first_chunk_mut::<MARK>().filter(|_| next() > 127) {
                *mark = 1u32.to_le_bytes();
            }
            let _ = Receiving::new(key()).open(&mut body);
        }
    }
}
