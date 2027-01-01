// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Opens the pictures of the world in another thread, and keeps only the ones that were seen last.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use kinetix_assets::{AssetError, Picture, WorldMap};

use super::zones::Zone;
use crate::minimap::Wake;

/// One megabyte each, at most. The largest view needs four of each of the eight floors.
const MOST_KEPT: usize = 40;
/// All that can be wanted at once: the pieces in sight and every zone.
const MOST_WAITING: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Wanted {
    Piece(usize),
    Zone(usize),
}

enum Opened {
    Piece(usize, Picture),
    Zone(Zone),
}

struct Kept {
    picture: Rc<Picture>,
    seen: u32,
}

pub struct Pictures {
    jobs: SyncSender<Wanted>,
    ready: Receiver<Result<Opened, AssetError>>,
    asked: HashSet<Wanted>,
    kept: HashMap<usize, Kept>,
    turn: u32,
}

impl Pictures {
    /// The zones are opened right away, if there is a use for them, and the pieces when they are wanted.
    pub fn start(world: Arc<WorldMap>, has_zones: bool, wake: Wake) -> std::io::Result<Self> {
        let (jobs, wanted) = sync_channel(MOST_WAITING);
        let (send, ready) = sync_channel(MOST_WAITING);
        let zones = if has_zones { world.masks.len() } else { 0 };
        std::thread::Builder::new().name("atlas".into()).spawn(move || {
            while let Ok(wanted) = wanted.recv() {
                let opened = match wanted {
                    Wanted::Piece(place) => world.pieces.get(place).map(|piece| {
                        let picture = Picture::open(&world.piece_path(piece), piece.size);
                        picture.map(|picture| Opened::Piece(place, picture))
                    }),
                    Wanted::Zone(place) => world.masks.get(place).map(|mask| {
                        let picture = Picture::open(&world.mask_path(mask), mask.size);
                        picture.map(|picture| Opened::Zone(Zone::new(mask, &picture)))
                    }),
                };
                if opened.is_some_and(|opened| send.send(opened).is_err()) {
                    return;
                }
                wake();
            }
        })?;
        let (asked, kept) = (HashSet::new(), HashMap::new());
        let mut pictures = Self { jobs, ready, asked, kept, turn: 0 };
        (0..zones).for_each(|place| pictures.ask(Wanted::Zone(place)));
        Ok(pictures)
    }

    fn ask(&mut self, wanted: Wanted) {
        // One that failed stays as asked, so that it is not asked for forever.
        if !self.asked.contains(&wanted) && self.jobs.try_send(wanted).is_ok() {
            self.asked.insert(wanted);
        }
    }

    /// Puts away what was opened. Returns whether there is something new, and the zones.
    pub fn update(&mut self) -> (bool, Vec<Zone>) {
        let (mut is_new, mut zones) = (false, Vec::new());
        for opened in self.ready.try_iter() {
            match opened {
                Ok(Opened::Piece(place, picture)) => {
                    self.asked.remove(&Wanted::Piece(place));
                    self.kept.insert(place, Kept { picture: Rc::new(picture), seen: self.turn });
                }
                Ok(Opened::Zone(zone)) => zones.push(zone),
                Err(error) => {
                    eprintln!("a picture of the world is not seen: {error}");
                    continue;
                }
            }
            is_new = true;
        }
        while self.kept.len() > MOST_KEPT {
            let oldest = self.kept.iter().min_by_key(|(_, kept)| kept.seen).map(|(place, _)| *place);
            oldest.and_then(|place| self.kept.remove(&place));
        }
        (is_new, zones)
    }

    /// Before the world is painted again.
    pub fn begin(&mut self) {
        self.turn = self.turn.wrapping_add(1);
    }

    /// `None` while it is opened.
    pub fn piece(&mut self, place: usize) -> Option<Rc<Picture>> {
        let Some(kept) = self.kept.get_mut(&place) else {
            self.ask(Wanted::Piece(place));
            return None;
        };
        kept.seen = self.turn;
        Some(kept.picture.clone())
    }
}
