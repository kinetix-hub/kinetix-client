// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::fmt;

use thiserror::Error;

use crate::bytes::{Input, Output, ReadError};
use crate::rsa::{BLOCK, ServerKey};
use crate::xtea::Key;

const VERSION: u16 = 1540;
/// The official client on Windows.
const SYSTEM: u16 = 5;

const LOGIN: u8 = 0x0A;
const REFUSED: u8 = 0x14;
const WAIT: u8 = 0x16;
const SUCCESS: u8 = 0x17;
const CHALLENGE: u8 = 0x1F;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LoginError {
    #[error(transparent)]
    Read(#[from] ReadError),
    #[error("the server answered with {0:#04x}, which does not belong in a login")]
    Unexpected(u8),
    #[error("the session and the name of the character are too long")]
    TooLong,
}

/// What the server says first. It has to come back with the login, so that an old one cannot be sent again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Challenge {
    time: u32,
    random: u8,
}

impl Challenge {
    pub fn read(message: &[u8]) -> Result<Self, LoginError> {
        let mut input = Input::new(message);
        match input.u8()? {
            CHALLENGE => Ok(Self { time: input.u32()?, random: input.u8()? }),
            other => Err(LoginError::Unexpected(other)),
        }
    }
}

/// Who wants to enter.
#[derive(Clone)]
pub struct LoginRequest {
    /// Given by the login on the website. It opens the account, so it is never written to a log.
    pub session: String,
    pub character: String,
    /// Which files of the game this client has.
    pub assets: String,
}

impl fmt::Debug for LoginRequest {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("LoginRequest").field("character", &self.character).finish_non_exhaustive()
    }
}

impl LoginRequest {
    pub fn write(&self, challenge: Challenge, server: &ServerKey, key: &Key) -> Result<Vec<u8>, LoginError> {
        // The first zero tells the server that it opened this with the right key.
        let secret = key.words().into_iter().fold(Output::default().u8(0), Output::u32);
        // No game master.
        let secret = secret.u8(0).text(&self.session).text(&self.character);
        let secret = secret.u32(challenge.time).u8(challenge.random).done();
        let mut block = [0; BLOCK];
        block.get_mut(..secret.len()).ok_or(LoginError::TooLong)?.copy_from_slice(&secret);

        let open = Output::default().u8(LOGIN).u16(SYSTEM).u16(VERSION).u32(VERSION.into());
        // No preview of the next version.
        let open = open.text(&VERSION.to_string()).text(&self.assets).u8(0);
        Ok(open.bytes(&server.hide(&block)).done())
    }
}

/// What the server decided about a login.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Entered(Greeting),
    Refused(String),
    /// The world is full. Trying again after these seconds keeps the place in the line.
    Wait {
        text: String,
        seconds: u8,
    },
}

/// The first things the server tells to who entered.
#[derive(Debug, Clone, PartialEq)]
pub struct Greeting {
    pub player: u32,
    /// Milliseconds between two steps of the time of the server.
    pub beat: u16,
    /// Numbers of the formula that gives the time of a step.
    pub speed: [f64; 3],
    /// Players choose whom they reach, and see the frames of their fights.
    pub changes_pvp_frame: bool,
    pub has_expert_mode: bool,
    pub store_images: String,
    pub coins_in_a_pack: u16,
    pub chooses_who_finds: bool,
}

impl Greeting {
    pub(crate) fn read(input: &mut Input) -> Result<Self, ReadError> {
        Ok(Self {
            player: input.u32()?,
            beat: input.u16()?,
            speed: [input.decimal()?, input.decimal()?, input.decimal()?],
            changes_pvp_frame: input.flag()?,
            has_expert_mode: input.flag()?,
            store_images: input.text()?,
            coins_in_a_pack: input.u16()?,
            chooses_who_finds: input.flag()?,
        })
    }
}

impl Reply {
    /// Other messages may come after it.
    pub fn read(message: &[u8]) -> Result<Self, LoginError> {
        let mut input = Input::new(message);
        Ok(match input.u8()? {
            SUCCESS => Self::Entered(Greeting::read(&mut input)?),
            REFUSED => {
                let text = input.text()?;
                // Which screen to go back to.
                input.u8()?;
                Self::Refused(text)
            }
            WAIT => Self::Wait { text: input.text()?, seconds: input.u8()? },
            other => return Err(LoginError::Unexpected(other)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(session: &str) -> LoginRequest {
        LoginRequest { session: session.into(), character: "Olá".into(), assets: "ab".into() }
    }

    #[test]
    fn the_challenge_is_read_and_nothing_else() {
        assert_eq!(Challenge::read(&[0x1F, 1, 2, 3, 4, 5]), Ok(Challenge { time: 0x0403_0201, random: 5 }));
        assert_eq!(Challenge::read(&[0x1F, 1, 2, 3, 4]), Err(ReadError { missing: 1 }.into()));
        assert_eq!(Challenge::read(b"HTTP/1.1"), Err(LoginError::Unexpected(b'H')));
    }

    #[test]
    fn the_open_part_of_the_login_has_the_right_bytes() {
        let key = ServerKey::from_hex(&"f".repeat(256)).unwrap();
        let challenge = Challenge { time: 1, random: 2 };
        let login = request("secret").write(challenge, &key, &Key::new([7; 16])).unwrap();
        let open = [0x0A, 5, 0, 4, 6, 4, 6, 0, 0, 4, 0, b'1', b'5', b'4', b'0', 2, 0, b'a', b'b', 0];
        assert_eq!(login[..open.len()], open);
        assert_eq!(login.len(), open.len() + BLOCK);
        assert!(!login.windows(6).any(|bytes| bytes == b"secret"));
    }

    #[test]
    fn secrets_that_do_not_fit_are_refused_and_never_shown() {
        let key = ServerKey::from_hex(&"f".repeat(256)).unwrap();
        let challenge = Challenge { time: 1, random: 2 };
        let long = request(&"x".repeat(120));
        assert_eq!(long.write(challenge, &key, &Key::new([7; 16])), Err(LoginError::TooLong));
        assert!(!format!("{long:?} {:?}", Key::new([7; 16])).contains("xx"));
    }

    #[test]
    fn every_answer_is_read_and_a_short_one_is_refused() {
        let refused = [0x14, 2, 0, b'N', b'o', 0];
        let wait = [0x16, 2, 0, b'N', b'o', 20];
        let mut entered = vec![0x17, 9, 0, 0, 0, 50, 0];
        entered.extend([3, 0xFF, 0xFF, 0xFF, 0x7F].repeat(3));
        entered.extend([1, 0, 0, 0, 25, 0, 1]);
        assert_eq!(Reply::read(&refused).unwrap(), Reply::Refused("No".into()));
        assert_eq!(Reply::read(&wait).unwrap(), Reply::Wait { text: "No".into(), seconds: 20 });
        let with_more = [&entered[..], &[0x1A, 0]].concat();
        let Reply::Entered(greeting) = Reply::read(&with_more).unwrap() else { panic!("not in") };
        assert_eq!((greeting.player, greeting.beat, greeting.coins_in_a_pack), (9, 50, 25));
        for whole in [&refused[..], &wait, &entered] {
            for size in 0..whole.len() {
                assert!(Reply::read(&whole[..size]).is_err());
            }
        }
    }
}
