// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A wheel as a code that players give each other, as the official client and its site write and read it.
//!
//! The first letter is the vocation and then comes the version. `1` has sixty bytes, deflated and as letters: the points
//! of each slice and the three mods of the gem in each vessel. `0` is the same, but its mods are of another time. The
//! first codes had two letters and only the points, as they are.

use kinetix_protocol::SLICES;
use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::decompress_to_vec_with_limit;

use super::board::{self, Points};
use crate::base64;

const LETTERS: [char; 5] = ['K', 'P', 'S', 'D', 'M'];
const FIRST_LETTERS: [&str; 5] = ["EK", "RP", "MS", "ED", "EM"];
/// How long a code of the first ones is.
const FIRST_SIZE: usize = 50;
const SIZE: usize = SLICES + 8 * 3;
const NO_MOD: u8 = 255;
const LAST_BASIC: u8 = 48;
const LAST_SUPREME: u8 = 113;
/// Much more than a code and its address need.
const MOST_LETTERS: usize = 512;
/// The best of the library.
const LEVEL: u8 = 10;

/// The mods of a gem, as many as it has.
pub type Mods = Vec<u8>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coded {
    /// From 1 to 5.
    pub vocation: u8,
    pub points: Points,
    /// What the gem of each vessel has. Empty without one.
    pub gems: [Mods; 8],
    /// From before its mods were the ones of today.
    pub is_old: bool,
}

pub fn write(vocation: u8, points: &Points, gems: &[Mods; 8]) -> Option<String> {
    let letter = LETTERS.get(usize::from(vocation).checked_sub(1)?)?;
    let mut bytes: Vec<u8> = points.iter().map(|points| (*points).min(u8::MAX.into()) as u8).collect();
    for gem in gems {
        bytes.extend((0..3).map(|place| gem.get(place).copied().unwrap_or(NO_MOD)));
    }
    let text = base64::encode(&compress_to_vec(&bytes, LEVEL));
    let text = text.trim_end_matches('=').replace('+', "-").replace('/', "_");
    Some(format!("{letter}1{text}"))
}

/// Reads a code, or the address of a wheel in the site. `None` when it is not one of a wheel that can exist.
pub fn read(text: &str) -> Option<Coded> {
    let text = text.trim();
    if text.len() > MOST_LETTERS || !text.is_ascii() {
        return None;
    }
    let code = text.split_once("code=").map_or(text, |(_, code)| code.split(['&', '#']).next().unwrap_or(code));
    let (begin, rest) = code.split_at_checked(2)?;
    let numbered = |at: usize| at as u8 + 1;
    if let Some(at) = FIRST_LETTERS.iter().position(|own| *own == begin) {
        let bytes = bytes_of(rest).filter(|_| code.len() == FIRST_SIZE)?;
        return Some(Coded {
            vocation: numbered(at),
            points: points_of(&bytes)?,
            gems: Default::default(),
            is_old: true,
        });
    }
    let (letter, version) = begin.split_at_checked(1)?;
    let vocation = numbered(LETTERS.iter().position(|own| letter.starts_with(*own))?);
    let is_old = match version {
        "0" => true,
        "1" => false,
        _ => return None,
    };
    let bytes = decompress_to_vec_with_limit(&bytes_of(rest)?, SIZE).ok().filter(|bytes| bytes.len() == SIZE)?;
    let (points, gems) = bytes.split_at_checked(SLICES)?;
    let mut read: [Mods; 8] = Default::default();
    if !is_old {
        for (gem, mods) in read.iter_mut().zip(gems.chunks(3)) {
            *gem = mods_of(mods);
        }
    }
    Some(Coded { vocation, points: points_of(points)?, gems: read, is_old })
}

fn bytes_of(text: &str) -> Option<Vec<u8>> {
    let mut text = text.trim_end_matches('=').replace('-', "+").replace('_', "/");
    text.extend(std::iter::repeat_n('=', text.len().next_multiple_of(4) - text.len()));
    base64::decode(&text)
}

fn points_of(bytes: &[u8]) -> Option<Points> {
    let points = <[u8; SLICES]>::try_from(bytes).ok()?.map(u16::from);
    board::is_valid(&points).then_some(points)
}

/// Nothing when the numbers are not of a gem that can exist.
fn mods_of(bytes: &[u8]) -> Mods {
    let &[first, second, supreme] = bytes else { return Mods::new() };
    match (first <= LAST_BASIC, second, supreme) {
        (true, NO_MOD, NO_MOD) => vec![first],
        (true, ..=LAST_BASIC, NO_MOD) => vec![first, second],
        (true, ..=LAST_BASIC, ..=LAST_SUPREME) => vec![first, second, supreme],
        _ => Mods::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points() -> Points {
        let mut points = [0; SLICES];
        (points[14], points[8], points[2]) = (50, 75, 40);
        points
    }

    fn gems() -> [Mods; 8] {
        let mut gems: [Mods; 8] = Default::default();
        (gems[0], gems[1], gems[2]) = (vec![31], vec![3, 4], vec![5, 6, 113]);
        gems
    }

    #[test]
    fn a_wheel_becomes_a_code_and_comes_back() {
        for (vocation, letter) in (1..).zip(LETTERS) {
            let code = write(vocation, &points(), &gems()).unwrap();
            assert!(code.starts_with(&format!("{letter}1")) && !code.contains(['+', '/', '=']), "{code}");
            let read_back = read(&code).unwrap();
            assert_eq!(read_back, Coded { vocation, points: points(), gems: gems(), is_old: false });
            let address = format!("https://www.example.com/?subtopic=planner&code={code}&more=1");
            assert_eq!(read(&address).unwrap(), read_back);
        }
        assert_eq!(write(0, &points(), &gems()), None);
        assert_eq!(write(6, &points(), &gems()), None);
    }

    #[test]
    fn older_codes_have_only_the_points() {
        let code = write(3, &points(), &gems()).unwrap().replace("S1", "S0");
        let old = Coded { vocation: 3, points: points(), gems: Default::default(), is_old: true };
        assert_eq!(read(&code), Some(old.clone()));
        let bytes = points().map(|points| points as u8);
        assert_eq!(read(&format!("MS{}", base64::encode(&bytes))), Some(old));
    }

    #[test]
    fn anything_else_is_not_a_wheel() {
        let whole = write(1, &points(), &gems()).unwrap();
        let mut unreached = points();
        unreached[35] = 10;
        let unreached = write(1, &unreached, &gems()).unwrap();
        let long = "K1".to_owned() + &"A".repeat(600);
        // Much more than sixty bytes, deflated.
        let huge = format!("K1{}", base64::encode(&compress_to_vec(&[0; 100_000], LEVEL)).trim_end_matches('='));
        for wrong in ["", "K", "K1", "K2AAAA", "X1AAAA", "EKAA", "çç", "code=", &whole[..20], &unreached, &long, &huge]
        {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn mods_that_no_gem_has_are_left_out() {
        assert!(mods_of(&[49, 255, 255]).is_empty());
        assert!(mods_of(&[1, 255, 3]).is_empty());
        assert!(mods_of(&[1, 2, 114]).is_empty());
        assert_eq!(mods_of(&[1, 2, 113]), [1, 2, 113]);
    }
}
