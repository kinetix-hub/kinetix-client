// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is heard in a place: one sound that never ends, and others that come now and then.

use crate::settings::Group;
use crate::speaker::{Hall, Voice};

const FADE: u32 = 1000;
/// Whatever the file says, the same sound does not come faster than this.
const SHORTEST: u64 = 100;

struct Loose {
    effect: u32,
    /// About how many milliseconds are between two.
    every: u64,
    due: u64,
}

#[derive(Default)]
pub struct Ambience {
    /// Zero where there is none.
    pub wanted: u32,
    playing: u32,
    voice: Option<Voice>,
    loose: Vec<Loose>,
}

impl Ambience {
    /// Goes on as the player hears it. Returns when to look again.
    pub fn update(&mut self, hall: &mut Hall<'_>, is_heard: bool) -> Option<u64> {
        let wanted = if is_heard { self.wanted } else { 0 };
        if self.playing != wanted {
            if let Some(voice) = self.voice.take() {
                hall.speaker.stop(voice, if is_heard { FADE } else { 0 });
            }
            self.playing = wanted;
            self.begin(hall);
        }
        for loose in &mut self.loose {
            if loose.due <= hall.now {
                loose.due = hall.now + around(hall, loose.every);
                hall.play_effect(loose.effect, Group::Ambience, 1.0);
            }
        }
        self.loose.iter().map(|loose| loose.due).min()
    }

    fn begin(&mut self, hall: &mut Hall<'_>) {
        self.loose.clear();
        let Some(ambience) = hall.sounds.ambience(self.playing) else { return };
        self.voice = hall.repeat(ambience.file, 1.0, FADE);
        for &(effect, seconds) in &ambience.effects {
            let every = u64::from(seconds) * 1000;
            let due = around(hall, every);
            self.loose.push(Loose { effect, every, due });
        }
        // The first one comes at once, and the others after it.
        let first = self.loose.iter().map(|loose| loose.due).min().unwrap_or_default();
        for loose in &mut self.loose {
            loose.due = hall.now + (loose.due - first);
        }
    }

    /// Everything stopped, because there is nothing to play it.
    pub fn forget(&mut self) {
        self.playing = 0;
        self.voice = None;
        self.loose.clear();
    }
}

/// Half more or less.
fn around(hall: &mut Hall<'_>, every: u64) -> u64 {
    hall.chance.between((every / 2, every + every / 2)).max(SHORTEST)
}
