// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The map that was seen, a square at a time. Only the squares in use are in the memory.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use kinetix_core::Position;

use crate::file::{Key, SIDE, Sheets};
use crate::keeper::{Keeper, Read};
use crate::{BLOCKED, SLOWEST, UNKNOWN, file};

/// Of 128 KB each. The player sees at most four of them on each of eight floors, and the map at the side shows four more.
const MOST_SQUARES: usize = 48;
/// What was seen goes to the disk this long after, so that little is lost if the computer turns off.
const SAVE_AFTER: Duration = Duration::from_secs(60);

/// A tile, as it was seen now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Seen {
    pub color: u8,
    /// How slow it is to walk on. `None` when nobody walks there, whatever else is on it.
    pub slowness: Option<u16>,
}

struct Square {
    sheets: Sheets,
    /// What was in the files is here too.
    is_read: bool,
    is_asked: bool,
    /// It has something that the files do not.
    is_changed: bool,
    /// Its files cannot be read, and stay as they are.
    is_locked: bool,
    /// When it was last used.
    used: u64,
}

pub struct Explored {
    squares: HashMap<Key, Square>,
    /// Nothing without a folder: what is seen is only remembered.
    keeper: Option<Keeper>,
    /// Counts the times that it was used.
    moment: u64,
    revision: u64,
    save_at: Option<Instant>,
}

fn place(at: Position) -> (Key, usize) {
    let ([column, x], [line, y]) = (at.x.to_be_bytes(), at.y.to_be_bytes());
    ((column, line, at.z), usize::from(y) * SIDE + usize::from(x))
}

impl Explored {
    /// `wake` is called, from another thread, when something that was asked for is here.
    pub fn open(folder: Option<PathBuf>, wake: impl Fn() + Send + 'static) -> Self {
        let keeper = folder.and_then(|folder| {
            Keeper::open(folder, wake)
                .inspect_err(|error| eprintln!("the map that is seen will not be kept: {error}"))
                .ok()
        });
        Self { squares: HashMap::new(), keeper, moment: 0, revision: 0, save_at: None }
    }

    /// Changes when a color does.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// What was asked for is read, and what was seen is written, each at its time.
    pub fn update(&mut self, now: Instant) {
        while let Some((key, read)) = self.keeper.as_ref().and_then(Keeper::take) {
            if let Some(square) = self.squares.get_mut(&key) {
                square.is_locked = matches!(read, Read::Failed);
                if let Read::Sheets(sheets) = read {
                    square.join(&sheets);
                    self.revision += 1;
                }
                square.is_read = true;
            }
        }
        if self.squares.values().any(|square| square.is_changed) {
            let at = *self.save_at.get_or_insert(now + SAVE_AFTER);
            if at <= now {
                self.save();
                self.save_at = None;
            }
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.save_at
    }

    fn save(&mut self) {
        let Some(keeper) = &self.keeper else { return };
        for (key, square) in &mut self.squares {
            if square.is_changed && square.is_read && !square.is_locked {
                square.is_changed = !keeper.write(*key, &square.sheets);
            }
        }
    }

    /// Puts what is seen now over what was seen before.
    pub fn record(&mut self, at: Position, seen: Seen) {
        let (key, index) = place(at);
        let is_kept = self.keeper.is_some();
        let square = self.square(key);
        let cost = seen.slowness.map_or(BLOCKED, |slowness| slowness.min(SLOWEST.into()) as u8);
        let color = if seen.color < file::COLORS { seen.color } else { 0 };
        let (Some(old_color), Some(old_cost)) =
            (square.sheets.colors.get_mut(index), square.sheets.costs.get_mut(index))
        else {
            return;
        };
        if (*old_color, *old_cost) != (color, cost) {
            let is_seen = *old_color != color;
            (*old_color, *old_cost) = (color, cost);
            square.is_changed |= is_kept;
            self.revision += u64::from(is_seen);
        }
    }

    /// Before asking for the tiles of a floor between two corners: those that are in the files come after some time.
    pub fn want(&mut self, first: (u16, u16), last: (u16, u16), floor: u8) {
        self.moment += 1;
        for column in first.0 >> 8..=last.0 >> 8 {
            for line in first.1 >> 8..=last.1 >> 8 {
                self.square((column as u8, line as u8, floor));
            }
        }
    }

    /// Zero when it was not seen, or has no color.
    pub fn color(&self, at: Position) -> u8 {
        let (key, index) = place(at);
        self.squares.get(&key).and_then(|square| square.sheets.colors.get(index)).copied().unwrap_or(0)
    }

    pub fn cost(&self, at: Position) -> u8 {
        let (key, index) = place(at);
        self.squares.get(&key).and_then(|square| square.sheets.costs.get(index)).copied().unwrap_or(UNKNOWN)
    }

    /// Whether everything that was asked for is here.
    pub fn is_ready(&self) -> bool {
        self.squares.values().all(|square| square.is_read)
    }

    fn square(&mut self, key: Key) -> &mut Square {
        if !self.squares.contains_key(&key) {
            self.make_room();
        }
        let (keeper, moment) = (&self.keeper, self.moment);
        let square = self.squares.entry(key).or_insert_with(|| Square {
            sheets: Sheets::default(),
            is_read: keeper.is_none(),
            is_asked: false,
            is_changed: false,
            is_locked: false,
            used: moment,
        });
        square.used = moment;
        if !square.is_read && !square.is_asked {
            square.is_asked = keeper.as_ref().is_some_and(|keeper| keeper.read(key));
        }
        square
    }

    /// The square that was not used for the longest time goes to the disk.
    fn make_room(&mut self) {
        while self.squares.len() >= MOST_SQUARES {
            let Some(key) = self.squares.iter().min_by_key(|(_, square)| square.used).map(|(key, _)| *key) else {
                return;
            };
            if let Some(square) = self.squares.remove(&key) {
                self.keep(key, square);
            }
        }
    }

    fn keep(&self, key: Key, square: Square) {
        // What was not read yet would write over the files.
        if let Some(keeper) = self.keeper.as_ref().filter(|_| square.is_changed && square.is_read && !square.is_locked)
        {
            keeper.write_all(key, square.sheets);
        }
    }

    /// Writes a file beside the ones of the map, after what is waiting.
    pub(crate) fn put(&self, path: PathBuf, bytes: Vec<u8>) {
        if let Some(keeper) = &self.keeper {
            keeper.put(path, bytes);
        }
    }
}

impl Drop for Explored {
    fn drop(&mut self) {
        for (key, square) in std::mem::take(&mut self.squares) {
            self.keep(key, square);
        }
    }
}

impl Square {
    /// What was seen while the files were read stays over them.
    fn join(&mut self, read: &Sheets) {
        self.is_changed = false;
        let own = self.sheets.colors.iter_mut().zip(&mut self.sheets.costs);
        for ((color, cost), (&read_color, &read_cost)) in own.zip(read.colors.iter().zip(&read.costs)) {
            if *cost == UNKNOWN {
                (*color, *cost) = (read_color, read_cost);
            } else if (*color, *cost) != (read_color, read_cost) {
                self.is_changed = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(explored: &mut Explored) {
        for _ in 0..500 {
            explored.update(Instant::now());
            if explored.is_ready() {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("nothing was read");
    }

    const GRASS: Seen = Seen { color: 24, slowness: Some(150) };
    const WALL: Seen = Seen { color: 86, slowness: None };

    #[test]
    fn what_was_seen_is_there_the_next_time() {
        let folder = std::env::temp_dir().join(format!("kinetix-explored-{}", std::process::id()));
        let at = |x, y| Position { x, y, z: 7 };
        let mut explored = Explored::open(Some(folder.clone()), || {});
        // On both sides of the line between two squares.
        explored.record(at(0x7CFF, 0x7900), GRASS);
        explored.record(at(0x7D00, 0x7900), WALL);
        assert!(explored.revision() == 2 && explored.cost(at(0x7D01, 0x7900)) == UNKNOWN);
        explored.record(at(0x7D00, 0x7900), WALL);
        assert_eq!(explored.revision(), 2);
        wait(&mut explored);
        drop(explored);

        let mut explored = Explored::open(Some(folder.clone()), || {});
        // Seen before the files are read, it stays.
        explored.record(at(0x7D00, 0x7900), GRASS);
        explored.want((0x7CFF, 0x7900), (0x7D00, 0x7901), 7);
        wait(&mut explored);
        assert_eq!((explored.color(at(0x7CFF, 0x7900)), explored.cost(at(0x7CFF, 0x7900))), (24, 150));
        assert_eq!((explored.color(at(0x7D00, 0x7900)), explored.cost(at(0x7D00, 0x7900))), (24, 150));
        assert_eq!(explored.color(at(0x7D05, 0x7900)), 0);
        // Written after a while, without closing.
        let later = Instant::now() + 2 * SAVE_AFTER;
        assert!(explored.wake_at().is_some_and(|at| at < later));
        explored.update(later);
        assert!(explored.wake_at().is_none() && explored.squares.values().all(|square| !square.is_changed));
        drop(explored);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_memory_has_an_end_and_nothing_is_lost() {
        let folder = std::env::temp_dir().join(format!("kinetix-far-{}", std::process::id()));
        let mut explored = Explored::open(Some(folder.clone()), || {});
        let at = |number: u16| Position { x: number * 256, y: 300, z: 7 };
        for number in 0..80 {
            explored.want((at(number).x, 300), (at(number).x, 300), 7);
            explored.record(at(number), GRASS);
            wait(&mut explored);
            assert!(explored.squares.len() <= MOST_SQUARES);
        }
        assert_eq!(explored.color(at(0)), 0);
        for number in 0..80 {
            explored.want((at(number).x, 300), (at(number).x, 300), 7);
            wait(&mut explored);
            assert_eq!(explored.color(at(number)), 24, "{number}");
        }
        drop(explored);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn without_a_folder_it_is_only_remembered() {
        let mut explored = Explored::open(None, || {});
        explored.record(Position { x: 1, y: 2, z: 3 }, Seen { color: 230, slowness: Some(900) });
        explored.update(Instant::now());
        assert!(explored.is_ready() && explored.wake_at().is_none());
        assert_eq!(
            (explored.color(Position { x: 1, y: 2, z: 3 }), explored.cost(Position { x: 1, y: 2, z: 3 })),
            (0, 250)
        );
    }
}
