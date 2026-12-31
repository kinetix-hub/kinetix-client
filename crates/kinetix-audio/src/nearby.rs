// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Things of the map that are heard from near, such as a fire or a waterfall.

use kinetix_assets::ThingSound;

use crate::loudness;
use crate::speaker::{Hall, Voice};

const FADE: u32 = 500;
/// The game has nine kinds of them.
const MOST: usize = 16;

/// Some of the same kind around the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nearby {
    /// Which of the kinds that the files of the sounds know.
    pub thing: usize,
    pub count: u32,
    /// To the nearest one.
    pub steps: u32,
}

struct Playing {
    thing: usize,
    file: u32,
    steps: u32,
    voice: Option<Voice>,
}

#[derive(Default)]
pub struct Things {
    pub around: Vec<Nearby>,
    playing: Vec<Playing>,
}

impl Things {
    pub fn update(&mut self, hall: &mut Hall<'_>, is_heard: bool) {
        let around = if is_heard { self.around.as_slice() } else { &[] };
        let wanted: Vec<_> = around
            .iter()
            .take(MOST)
            .filter_map(|near| Some((near, file_for(hall.sounds.thing(near.thing)?, near.count)?)))
            .collect();
        self.playing.retain(|playing| {
            let stays = wanted.iter().any(|(near, file)| (near.thing, *file) == (playing.thing, playing.file));
            if let Some(voice) = playing.voice.filter(|_| !stays) {
                hall.speaker.stop(voice, if is_heard { FADE } else { 0 });
            }
            stays
        });
        for (near, file) in wanted {
            match self.playing.iter_mut().find(|playing| playing.thing == near.thing) {
                Some(playing) if playing.steps == near.steps => {}
                Some(playing) => {
                    playing.steps = near.steps;
                    if let Some(voice) = playing.voice {
                        hall.speaker.set_loudness(voice, loudness(near.steps), FADE);
                    }
                }
                None => {
                    let voice = hall.repeat(file, loudness(near.steps), FADE);
                    self.playing.push(Playing { thing: near.thing, file, steps: near.steps, voice });
                }
            }
        }
    }

    pub fn forget(&mut self) {
        self.playing.clear();
    }
}

/// The one for the largest amount that there is.
fn file_for(thing: &ThingSound, count: u32) -> Option<u32> {
    thing.files.iter().filter(|(least, _)| *least <= count).max_by_key(|(least, _)| *least).map(|(_, file)| *file)
}
