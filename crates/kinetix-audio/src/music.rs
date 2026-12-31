// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which music plays, and how long it is quiet between two.

use std::collections::BTreeMap;

use kinetix_assets::MusicKind;

use crate::settings::Group;
use crate::speaker::{Hall, Play, Voice};

const FADE: u32 = 2000;
/// How often it is looked whether the music ended.
const LOOK: u64 = 1000;
/// Seconds from and to, of quiet: after the music of the login, and between two others.
const FIRST: (u64, u64) = (10, 120);
const BETWEEN: (u64, u64) = (120, 600);
/// Seconds until the same one can come again.
const AGAIN: (u64, u64) = (600, 1200);
const AGAIN_AT_ONCE: (u64, u64) = (60, 180);

struct Playing {
    id: u32,
    kind: MusicKind,
    voice: Voice,
}

#[derive(Default)]
pub struct Music {
    /// Zero when there is none.
    pub wanted: u32,
    followed: u32,
    playing: Option<Playing>,
    /// It is quiet until then.
    quiet_until: u64,
    not_before: BTreeMap<u32, u64>,
}

impl Music {
    pub fn update(&mut self, hall: &mut Hall<'_>, is_heard: bool, has_anthem: bool) -> Option<u64> {
        let kind = |id| hall.sounds.music(id).map(|music| music.kind);
        let wanted = kind(self.wanted);
        if self.followed != self.wanted {
            self.followed = self.wanted;
            self.give_way(hall, wanted);
        }
        if let Some(playing) = &self.playing {
            let is_wanted = is_heard && (playing.kind != MusicKind::Title || has_anthem);
            if !is_wanted {
                hall.speaker.stop(playing.voice, 0);
            } else if hall.speaker.is_playing(playing.voice) {
                return Some(hall.now + LOOK);
            }
            self.ended(hall, wanted);
        }
        if !is_heard || (wanted? == MusicKind::Title && !has_anthem) {
            return None;
        }
        let at = self.quiet_until.max(self.not_before.get(&self.wanted).copied().unwrap_or_default());
        if hall.now < at {
            return Some(at);
        }
        let music = hall.sounds.music(self.wanted)?;
        let play = Play { file: music.file, group: Group::Music, loudness: 1.0, pitch: 1.0, repeats: false, fade: 0 };
        if let Some(voice) = hall.speaker.play(play) {
            self.playing = Some(Playing { id: self.wanted, kind: music.kind, voice });
            return Some(hall.now + LOOK);
        }
        // One that cannot be played is not tried again and again.
        self.quiet_until = after(hall, BETWEEN);
        Some(self.quiet_until)
    }

    /// Another one was asked for. Only a common one is left to end.
    fn give_way(&mut self, hall: &mut Hall<'_>, wanted: Option<MusicKind>) {
        let comes_at_once = wanted.is_some_and(|kind| kind != MusicKind::Common);
        let playing = self.playing.as_ref().filter(|playing| playing.id != self.wanted);
        if comes_at_once {
            self.quiet_until = hall.now;
        } else if playing.is_some_and(|playing| playing.kind == MusicKind::Title) {
            self.quiet_until = after(hall, FIRST);
        }
        if let Some(playing) = playing.filter(|playing| comes_at_once || playing.kind != MusicKind::Common) {
            hall.speaker.stop(playing.voice, FADE);
        }
    }

    fn ended(&mut self, hall: &mut Hall<'_>, wanted: Option<MusicKind>) {
        let Some(ended) = self.playing.take() else { return };
        let again = match ended.kind {
            MusicKind::Common => Some(AGAIN),
            MusicKind::Immediate => Some(AGAIN_AT_ONCE),
            MusicKind::Title => None,
        };
        if let Some(again) = again {
            let at = after(hall, again);
            self.not_before.insert(ended.id, at);
        }
        self.quiet_until = match (wanted, ended.kind) {
            (Some(MusicKind::Immediate | MusicKind::Title), _) => hall.now,
            (_, MusicKind::Title) => after(hall, FIRST),
            _ => after(hall, BETWEEN),
        };
    }

    pub fn forget(&mut self) {
        self.playing = None;
    }
}

/// A moment between so many seconds from now.
fn after(hall: &mut Hall<'_>, (least, most): (u64, u64)) -> u64 {
    hall.now + hall.chance.between((least * 1000, most * 1000))
}
