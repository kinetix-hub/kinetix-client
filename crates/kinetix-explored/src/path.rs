// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The way from one tile to another, by what is known of the ground. The numbers are the ones of the official client.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use kinetix_core::{Position, Way};

use crate::BLOCKED;

/// Tiles to each side that are looked at.
const REACH: i32 = 110;
const SIDE: i32 = 2 * REACH + 1;
/// How many times more a diagonal step takes.
const DIAGONAL: u32 = 3;
/// Steps told to the server at once, and how far from the character they may go.
const MOST_STEPS: usize = 10;
const COLUMNS: i32 = 8;
const LINES: i32 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// The character is there, or as near as it can be.
    Here,
    /// The other floor is higher.
    Above,
    Below,
    TooFar,
    Closed,
    Steps {
        steps: Vec<Way>,
        /// Whether they arrive. If not, the way goes on from where they end.
        arrives: bool,
    },
}

/// `cost` has how slow each tile is, `UNKNOWN` or `BLOCKED`.
pub fn find(from: Position, to: Position, cost: impl Fn(Position) -> u8) -> Route {
    if from.z != to.z {
        return if to.z < from.z { Route::Above } else { Route::Below };
    }
    let (across, down) = (i32::from(to.x) - i32::from(from.x), i32::from(to.y) - i32::from(from.y));
    if across.abs() > REACH || down.abs() > REACH {
        return Route::TooFar;
    }
    if across == 0 && down == 0 {
        return Route::Here;
    }
    // The server says whether something is in the way.
    if let Some(way) = Way::between(from, to).filter(|way| !way.is_diagonal()) {
        return Route::Steps { steps: vec![way], arrives: true };
    }
    let grid = Grid::new(from, cost);
    let end = Grid::index(across, down);
    let is_closed = grid.cost(end) == BLOCKED;
    let Some(mut steps) = grid.search(end) else { return Route::Closed };
    if is_closed {
        // Beside something that is used from there, as a door that is locked.
        steps.pop();
    }
    if steps.is_empty() {
        return Route::Here;
    }
    let all = steps.len();
    let (mut x, mut y) = (0, 0);
    let is_near = |way: &Way| {
        let (across, down) = way.offset();
        (x, y) = (x + across, y + down);
        i32::abs(x) <= COLUMNS && i32::abs(y) <= LINES
    };
    let steps: Vec<_> = steps.into_iter().take(MOST_STEPS).take_while(is_near).collect();
    Route::Steps { arrives: steps.len() == all, steps }
}

/// The tiles around the character, line by line.
struct Grid {
    costs: Vec<u8>,
    least: u32,
}

impl Grid {
    const START: usize = Self::index(0, 0);

    fn new(from: Position, cost: impl Fn(Position) -> u8) -> Self {
        let around = (-REACH..=REACH).flat_map(|y| (-REACH..=REACH).map(move |x| (x, y)));
        // There is nothing outside the world.
        let costs: Vec<_> = around.map(|(x, y)| from.moved(x, y, 0).map_or(BLOCKED, &cost)).collect();
        let least = costs.iter().copied().min().unwrap_or(0).into();
        Self { costs, least }
    }

    const fn index(x: i32, y: i32) -> usize {
        ((y + REACH) * SIDE + x + REACH) as usize
    }

    fn offset(index: usize) -> (i32, i32) {
        (index as i32 % SIDE - REACH, index as i32 / SIDE - REACH)
    }

    fn cost(&self, index: usize) -> u8 {
        self.costs.get(index).copied().unwrap_or(BLOCKED)
    }

    /// The least that is still missing from a tile to the character.
    fn missing(&self, index: usize) -> u32 {
        let (x, y) = Self::offset(index);
        match x.unsigned_abs() + y.unsigned_abs() {
            0 => 0,
            tiles => u32::from(self.cost(index)) + (tiles - 1) * self.least,
        }
    }

    /// From the end to the character, so that each tile knows which one comes after it. All the steps, first one first.
    fn search(&self, end: usize) -> Option<Vec<Way>> {
        let mut spent = vec![u32::MAX; self.costs.len()];
        let mut next: Vec<Option<Way>> = vec![None; self.costs.len()];
        let mut open = BinaryHeap::new();
        *spent.get_mut(end)? = 0;
        open.push(Reverse((self.missing(end), 0, end)));
        while let Some(Reverse((_, so_far, index))) = open.pop() {
            if index == Self::START {
                break;
            }
            if spent.get(index).is_none_or(|best| *best < so_far) {
                continue;
            }
            let (x, y) = Self::offset(index);
            let cost = u32::from(self.cost(index));
            for way in Way::ALL {
                // Who comes by this way was on the other side of the tile.
                let (across, down) = way.offset();
                let (x, y) = (x - across, y - down);
                if x.abs() > REACH || y.abs() > REACH {
                    continue;
                }
                let before = Self::index(x, y);
                if before != Self::START && self.cost(before) == BLOCKED {
                    continue;
                }
                let total = so_far + if way.is_diagonal() { DIAGONAL * cost } else { cost };
                if let (Some(best), Some(next)) = (spent.get_mut(before), next.get_mut(before))
                    && total < *best
                {
                    (*best, *next) = (total, Some(way));
                    open.push(Reverse((total + self.missing(before), total, before)));
                }
            }
        }
        let mut steps = Vec::new();
        let mut at = (0, 0);
        while Self::index(at.0, at.1) != end {
            let way = (*next.get(Self::index(at.0, at.1))?)?;
            steps.push(way);
            at = (at.0 + way.offset().0, at.1 + way.offset().1);
        }
        Some(steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UNKNOWN;

    /// `#` is closed, `~` is slow, `?` was never seen, `a` is the character and `b` where it goes.
    fn walk(map: &[&str]) -> (Route, impl Fn(Position) -> u8) {
        let map: Vec<Vec<u8>> = map.iter().map(|line| line.as_bytes().to_vec()).collect();
        let place = |letter: u8| {
            let line = map.iter().position(|line| line.contains(&letter)).unwrap();
            let column = map[line].iter().position(|other| *other == letter).unwrap();
            Position { x: 1000 + column as u16, y: 1000 + line as u16, z: 7 }
        };
        let (from, to) = (place(b'a'), place(b'b'));
        let cost = move |at: Position| {
            let line = usize::from(at.y).checked_sub(1000).and_then(|line| map.get(line));
            match line.and_then(|line| line.get(usize::from(at.x).checked_sub(1000)?)) {
                None | Some(b'#') => BLOCKED,
                Some(b'~') => 250,
                Some(b'?') => UNKNOWN,
                Some(_) => 100,
            }
        };
        (find(from, to, &cost), cost)
    }

    fn steps(route: Route) -> Vec<Way> {
        let Route::Steps { steps, arrives: true } = route else { panic!("{route:?}") };
        steps
    }

    #[test]
    fn the_way_goes_around_what_is_closed_and_slow() {
        use Way::*;
        assert_eq!(steps(walk(&["a..b"]).0), [East; 3]);
        assert_eq!(steps(walk(&["a#b", "..."]).0), [South, East, East, North]);
        // Around costs 400, and through it 350.
        assert_eq!(steps(walk(&["a~b", "..."]).0), [East, East]);
        assert_eq!(steps(walk(&["a~~b", "...."]).0), [South, East, East, East, North]);
        assert_eq!(steps(walk(&["a?b", "###"]).0), [East, East]);
        // Diagonally only when there is no other way.
        assert_eq!(steps(walk(&["a#", "#b"]).0), [SouthEast]);
        assert_eq!(steps(walk(&["a.", ".b"]).0).len(), 2);
        assert_eq!(walk(&["a#b"]).0, Route::Closed);
    }

    #[test]
    fn a_closed_end_is_reached_from_beside_it() {
        let map = |at: Position| if at.x == 1003 { BLOCKED } else { 100 };
        let from = Position { x: 1000, y: 1000, z: 7 };
        assert_eq!(steps(find(from, Position { x: 1003, ..from }, map)), [Way::East; 2]);
        // The last step of the best way goes away, and what is left goes straight to its side.
        assert_eq!(steps(find(Position { x: 1002, y: 1001, z: 7 }, Position { x: 1003, ..from }, map)), [Way::North]);
        // Beside the character it is the server who says.
        assert_eq!(steps(find(Position { x: 1002, ..from }, Position { x: 1003, ..from }, map)), [Way::East]);
    }

    #[test]
    fn a_long_way_is_told_in_parts() {
        let from = Position { x: 1000, y: 1000, z: 7 };
        let to = |x: i32, y: i32, z: i32| from.moved(x, y, z).unwrap();
        let part = |to| match find(from, to, |_| 100) {
            Route::Steps { steps, arrives } => (steps.len(), arrives),
            other => panic!("{other:?}"),
        };
        assert_eq!((part(to(8, 0, 0)), part(to(9, 0, 0)), part(to(0, 7, 0))), ((8, true), (8, false), (6, false)));
        assert_eq!((part(to(5, 5, 0)), part(to(5, 6, 0))), ((10, true), (10, false)));
        assert_eq!(find(from, to(111, 0, 0), |_| 100), Route::TooFar);
        assert!(!part(to(110, -110, 0)).1);
        assert_eq!((find(from, to(1, 0, -1), |_| 1), find(from, to(1, 0, 1), |_| 1)), (Route::Above, Route::Below));
        assert_eq!(find(from, from, |_| BLOCKED), Route::Here);
        // At the corner of the world.
        let corner = Position { x: 1, y: 1, z: 0 };
        assert!(matches!(find(corner, Position { x: 5, y: 5, z: 0 }, |_| 1), Route::Steps { .. }));
    }

    #[test]
    fn the_way_is_never_worse_than_looking_at_every_one() {
        // Costs that look random, and the best cost found by trying again until nothing changes.
        let from = Position { x: 1006, y: 1006, z: 7 };
        for seed in 0..60_u32 {
            let costs: Vec<u8> = (0..169_u32)
                .map(|tile| match (tile * 7919 + seed * 104_729).wrapping_mul(2_654_435_761) >> 24 {
                    0..=60 => BLOCKED,
                    61..=90 => UNKNOWN,
                    other => (other as u8).min(250),
                })
                .collect();
            let cost = |at: Position| match (at.x.checked_sub(1000), at.y.checked_sub(1000)) {
                (Some(x @ 0..13), Some(y @ 0..13)) => costs[usize::from(y) * 13 + usize::from(x)],
                _ => BLOCKED,
            };
            let to = Position { x: 1000 + (seed % 13) as u16, y: 1000 + (seed / 5) as u16, z: 7 };
            if cost(to) == BLOCKED || Way::between(from, to).is_some() || from == to {
                continue;
            }
            let mut best = vec![u32::MAX; 169];
            best[6 * 13 + 6] = 0;
            for _ in 0..169 {
                for tile in 0..169 {
                    if best[tile] == u32::MAX {
                        continue;
                    }
                    let at = Position { x: 1000 + (tile % 13) as u16, y: 1000 + (tile / 13) as u16, z: 7 };
                    for way in Way::ALL {
                        let next = at.moved(way.offset().0, way.offset().1, 0).unwrap();
                        if cost(next) != BLOCKED {
                            let spent = u32::from(cost(next)) * if way.is_diagonal() { 3 } else { 1 };
                            let place = usize::from(next.y - 1000) * 13 + usize::from(next.x - 1000);
                            best[place] = best[place].min(best[tile] + spent);
                        }
                    }
                }
            }
            let known = best[usize::from(to.y - 1000) * 13 + usize::from(to.x - 1000)];
            let grid = Grid::new(from, cost);
            let end = Grid::index(i32::from(to.x) - 1006, i32::from(to.y) - 1006);
            let Some(steps) = grid.search(end) else {
                assert_eq!(known, u32::MAX, "{seed}");
                continue;
            };
            let (mut at, mut spent) = (from, 0);
            for way in steps {
                at = at.moved(way.offset().0, way.offset().1, 0).unwrap();
                assert_ne!(cost(at), BLOCKED);
                spent += u32::from(cost(at)) * if way.is_diagonal() { 3 } else { 1 };
            }
            assert_eq!((at, spent), (to, known), "{seed}");
        }
    }
}
