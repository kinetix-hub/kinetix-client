// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The slices of the Wheel of Destiny: how much fits in each one, what it gives and which ones open it. Everything as in
//! the official client.

use kinetix_protocol::SLICES;

use super::perks::Perk;

pub type Points = [u16; SLICES];

/// A quarter of the wheel, with the name of its color. In the order of the large perks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    Green,
    Red,
    Blue,
    Purple,
}

pub const DOMAINS: [Domain; 4] = [Domain::Green, Domain::Red, Domain::Blue, Domain::Purple];
/// How many points of a domain open each stage of its large perk.
pub const STAGES: [u16; 3] = [250, 500, 1000];

/// What each point of a slice gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Small {
    Health,
    Mana,
    HealthAndMana,
    Capacity,
    Mitigation,
}

#[derive(Debug)]
pub struct Slice {
    pub most: u16,
    pub small: Small,
    /// What it gives when it is full, by vocation.
    perks: [Perk; 5],
    pub domain: Domain,
    /// From 0 in the middle to 4 in the corner.
    pub ring: u8,
    /// Where it begins, in degrees from the right side to below.
    pub from: u16,
    /// Any of these opens it when it is full. Those of the middle are always open.
    openers: &'static [u8],
}

/// How many degrees a slice of each ring takes.
const WIDTHS: [u16; 5] = [90, 45, 30, 30, 60];
const RING: u16 = 50;
const GAP: u16 = 2;

impl Slice {
    /// `vocation` goes from 1 to 5.
    pub fn perk(&self, vocation: u8) -> Perk {
        let own = usize::from(vocation).saturating_sub(1);
        self.perks.get(own).copied().unwrap_or_default()
    }

    pub fn inner(&self) -> u16 {
        u16::from(self.ring) * (RING + GAP) + 1
    }

    pub fn outer(&self) -> u16 {
        self.inner() + RING
    }

    pub fn to(&self) -> u16 {
        self.from + WIDTHS.get(usize::from(self.ring)).copied().unwrap_or_default()
    }

    /// How far its picture is from the middle of the wheel, to the right and down.
    pub fn middle(&self) -> (f64, f64) {
        // The first ring has no point of its own, so its pictures go a little further.
        let away = if self.ring == 0 { 2.0 } else { 0.0 };
        let radius = f64::from(self.inner() + self.outer()) / 2.0 + away;
        let angle = (f64::from(self.from + self.to()) / 2.0).to_radians();
        (radius * angle.cos(), radius * angle.sin())
    }
}

use Domain::{Blue, Green, Purple, Red};
use Small::{Capacity, Health, HealthAndMana, Mana, Mitigation};

const fn slice(
    most: u16,
    small: Small,
    perks: [Perk; 5],
    domain: Domain,
    ring: u8,
    from: u16,
    openers: &'static [u8],
) -> Slice {
    Slice { most, small, perks, domain, ring, from, openers }
}

/// In the order of the messages.
pub const BOARD: [Slice; SLICES] = [
    slice(200, HealthAndMana, [8, 17, 35, 28, 39], Green, 4, 195, &[1, 6]),
    slice(150, Mitigation, [5; 5], Green, 3, 225, &[2, 7, 6, 0]),
    slice(100, Health, [6; 5], Green, 2, 240, &[7, 8, 3, 1]),
    slice(100, Mana, [7, 15, 34, 34, 40], Red, 2, 270, &[2, 9, 10, 4]),
    slice(150, Health, [37; 5], Red, 3, 285, &[3, 10, 11, 5]),
    slice(200, HealthAndMana, [12, 22, 27, 29, 44], Red, 4, 285, &[11, 4]),
    slice(150, Mitigation, [37; 5], Green, 3, 195, &[7, 12, 1, 0]),
    slice(100, Health, [14, 21, 26, 32, 42], Green, 2, 210, &[13, 8, 12, 2, 6, 1]),
    slice(75, Mana, [46; 5], Green, 1, 225, &[13, 14, 9, 2, 7]),
    slice(75, Capacity, [37; 5], Red, 1, 270, &[8, 15, 16, 3, 10]),
    slice(100, Mana, [13, 20, 36, 33, 43], Red, 2, 300, &[9, 16, 3, 17, 4, 11]),
    slice(150, Health, [5; 5], Red, 3, 315, &[10, 17, 4, 5]),
    slice(100, Health, [11, 19, 25, 30, 45], Green, 2, 180, &[7, 13, 18, 6]),
    slice(75, Mana, [7, 15, 34, 34, 40], Green, 1, 180, &[8, 14, 19, 12, 7]),
    slice(50, Capacity, [37; 5], Green, 0, 180, &[]),
    slice(50, Mitigation, [10, 18, 24, 31, 41], Red, 0, 270, &[]),
    slice(75, Capacity, [46; 5], Red, 1, 315, &[9, 15, 22, 17, 10]),
    slice(100, Mana, [6; 5], Red, 2, 330, &[16, 10, 23, 11]),
    slice(100, Mitigation, [5; 5], Blue, 2, 150, &[12, 19, 25, 24]),
    slice(75, Health, [46; 5], Blue, 1, 135, &[20, 13, 26, 18, 25]),
    slice(50, Mana, [12, 22, 27, 29, 44], Blue, 0, 90, &[]),
    slice(50, Health, [37; 5], Purple, 0, 0, &[]),
    slice(75, Mitigation, [7, 15, 34, 34, 40], Purple, 1, 0, &[21, 27, 16, 23, 28]),
    slice(100, Capacity, [11, 19, 25, 30, 45], Purple, 2, 0, &[22, 17, 28, 29]),
    slice(150, Capacity, [6; 5], Blue, 3, 135, &[18, 25, 31, 30]),
    slice(100, Mitigation, [13, 20, 36, 33, 43], Blue, 2, 120, &[26, 19, 18, 24, 31, 32]),
    slice(75, Health, [37; 5], Blue, 1, 90, &[20, 27, 19, 25, 32]),
    slice(75, Mitigation, [46; 5], Purple, 1, 45, &[21, 22, 26, 28, 33]),
    slice(100, Capacity, [14, 21, 26, 32, 42], Purple, 2, 30, &[22, 27, 23, 33, 29, 34]),
    slice(150, Mana, [37; 5], Purple, 3, 15, &[23, 28, 34, 35]),
    slice(200, HealthAndMana, [10, 18, 24, 31, 41], Blue, 4, 105, &[24, 31]),
    slice(150, Capacity, [37; 5], Blue, 3, 105, &[25, 24, 32, 30]),
    slice(100, Mitigation, [7, 15, 34, 34, 40], Blue, 2, 90, &[26, 33, 25, 31]),
    slice(100, Capacity, [5; 5], Purple, 2, 60, &[27, 32, 28, 34]),
    slice(150, Mana, [6; 5], Purple, 3, 45, &[28, 33, 29, 35]),
    slice(200, HealthAndMana, [9, 16, 23, 35, 38], Purple, 4, 15, &[29, 34]),
];

/// How many points a slice takes. Zero when there is no such slice.
pub fn most_of(slice: usize) -> u16 {
    BOARD.get(slice).map_or(0, |slice| slice.most)
}

pub fn is_full(points: &Points, slice: usize) -> bool {
    points.get(slice).is_some_and(|points| *points > 0 && *points >= most_of(slice))
}

/// Points can go into it: it is in the middle, or one beside it is full.
pub fn is_open(points: &Points, slice: usize) -> bool {
    let openers = BOARD.get(slice).map_or([].as_slice(), |slice| slice.openers);
    BOARD.get(slice).is_some_and(|slice| slice.ring == 0) || openers.iter().any(|&at| is_full(points, at.into()))
}

/// No slice has more than what fits, and there is a way from the middle to each one that has points.
pub fn is_valid(points: &Points) -> bool {
    if points.iter().zip(&BOARD).any(|(points, slice)| *points > slice.most) {
        return false;
    }
    let mut reached: Points = [0; SLICES];
    loop {
        let more: Vec<_> =
            (0..SLICES).filter(|&at| reached.get(at) != points.get(at) && is_open(&reached, at)).collect();
        if more.is_empty() {
            return reached == *points;
        }
        for at in more {
            if let (Some(reached), Some(own)) = (reached.get_mut(at), points.get(at)) {
                *reached = *own;
            }
        }
    }
}

/// Without the points of a slice, every other one is still reached.
pub fn can_be_emptied(points: &Points, slice: usize) -> bool {
    let mut without = *points;
    if let Some(own) = without.get_mut(slice) {
        *own = 0;
    }
    !is_full(points, slice) || is_valid(&without)
}

pub fn sum(points: &Points) -> u32 {
    points.iter().copied().map(u32::from).sum()
}

/// The points of the slices of a domain.
pub fn sum_of(points: &Points, domain: Domain) -> u32 {
    let own = points.iter().zip(&BOARD).filter(|(_, slice)| slice.domain == domain);
    own.map(|(points, _)| u32::from(*points)).sum()
}

/// How many full slices give this.
pub fn count(points: &Points, vocation: u8, perk: Perk) -> u8 {
    let full = (0..).zip(&BOARD).filter(|(at, slice)| slice.perk(vocation) == perk && is_full(points, *at));
    full.count() as u8
}

/// From 0 to 3, for so many points of a domain.
pub fn stage(points: u32) -> u8 {
    STAGES.iter().filter(|least| points >= u32::from(**least)).count() as u8
}

/// Puts up to this many points in a slice, of those that are left.
pub fn add(points: &mut Points, slice: usize, step: u32, left: u32) {
    if is_open(points, slice)
        && let Some(own) = points.get_mut(slice)
    {
        let room = u32::from(most_of(slice).saturating_sub(*own));
        *own += room.min(step).min(left) as u16;
    }
}

/// Takes up to this many points from a slice, unless another one needs it.
pub fn take(points: &mut Points, slice: usize, step: u32) {
    if can_be_emptied(points, slice)
        && let Some(own) = points.get_mut(slice)
    {
        *own -= step.min((*own).into()) as u16;
    }
}

/// Takes points away until no more than `most` are left and the rest is valid: first from slices that are not full, then
/// from full ones that no other needs, always from the furthest ring.
// ASSUMED(15.40): the official client takes them in this order too.
pub fn fit(points: &mut Points, most: u32) {
    if !is_valid(points) {
        *points = [0; SLICES];
    }
    loop {
        let over = sum(points).saturating_sub(most);
        if over == 0 {
            return;
        }
        let taken = (0..SLICES).filter(|&at| points.get(at).is_some_and(|own| *own > 0) && can_be_emptied(points, at));
        let last = taken.max_by_key(|&at| (!is_full(points, at), BOARD.get(at).map_or(0, |slice| slice.ring), at));
        let Some(own) = last.and_then(|at| points.get_mut(at)) else { return };
        *own -= (*own).min(over.min(u16::MAX.into()) as u16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(all: &[(usize, u16)]) -> Points {
        let mut points = [0; SLICES];
        for (slice, own) in all {
            points[slice - 1] = *own;
        }
        points
    }

    #[test]
    fn slices_are_opened_from_the_middle() {
        assert!(is_valid(&with(&[])));
        assert!(is_valid(&with(&[(15, 50), (9, 75), (3, 40)])));
        assert!(!is_valid(&with(&[(15, 49), (9, 1)])), "the one of the middle is not full");
        assert!(!is_valid(&with(&[(15, 51)])));
        // Each one of these opens the other, but nothing opens them.
        assert!(!is_valid(&with(&[(8, 100), (3, 100)])));
        assert!(is_open(&with(&[(15, 50)]), 13));
        assert!(!is_open(&with(&[(15, 50)]), 12));
    }

    #[test]
    fn a_slice_that_others_need_cannot_be_emptied() {
        let points = with(&[(15, 50), (16, 50), (9, 75), (10, 10)]);
        assert!(!can_be_emptied(&points, 14));
        assert!(can_be_emptied(&points, 15), "the other way is enough");
        assert!(can_be_emptied(&points, 9), "it was not full");
    }

    #[test]
    fn points_go_in_and_out_within_what_can_be() {
        let mut points = with(&[(15, 45)]);
        add(&mut points, 14, 10, 3);
        assert_eq!(points[14], 48, "only three were left");
        add(&mut points, 8, 10, 100);
        assert_eq!(points[8], 0, "it is not open yet");
        add(&mut points, 14, 1000, 1000);
        add(&mut points, 8, 10, 100);
        assert_eq!(points, with(&[(15, 50), (9, 10)]));
        take(&mut points, 14, 1);
        assert_eq!(points[14], 50, "the other one needs it");
        take(&mut points, 8, 1000);
        take(&mut points, 14, 1);
        assert_eq!(points, with(&[(15, 49)]));
    }

    #[test]
    fn points_that_are_too_many_leave_from_the_edge() {
        let mut points = with(&[(15, 50), (9, 75), (3, 40)]);
        fit(&mut points, 100);
        assert_eq!(points, with(&[(15, 50), (9, 50)]));
        let mut broken = with(&[(36, 200)]);
        fit(&mut broken, 500);
        assert_eq!(sum(&broken), 0);
    }

    /// The board is the same in its four quarters, and every slice beside a full one is open.
    #[test]
    fn the_whole_wheel_can_be_filled() {
        let full: Points = std::array::from_fn(most_of);
        assert!(is_valid(&full));
        for domain in DOMAINS {
            assert_eq!(sum_of(&full, domain), 1000);
        }
        assert_eq!((stage(249), stage(250), stage(999), stage(1000)), (0, 1, 2, 3));
        for vocation in 1..=5 {
            assert_eq!(count(&full, vocation, super::super::perks::VESSEL), 8);
        }
    }

    /// The pictures of the slices do not fall on each other, and each one opens those it touches.
    #[test]
    fn slices_that_open_each_other_are_beside_each_other() {
        for (at, slice) in BOARD.iter().enumerate() {
            for &opener in slice.openers {
                let other = &BOARD[usize::from(opener)];
                assert!(slice.ring.abs_diff(other.ring) <= 1, "{at} and {opener}");
                let ends = [(slice.from, other.to()), (other.from, slice.to())];
                let touches = ends.iter().all(|(from, to)| from % 360 <= *to)
                    || ends.iter().any(|(from, to)| from % 360 == to % 360);
                assert!(touches, "{at} and {opener}");
            }
        }
    }
}
