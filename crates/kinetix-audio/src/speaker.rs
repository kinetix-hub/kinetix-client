// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the rest of this crate needs from what makes the sounds.

use kinetix_assets::Sounds;

use crate::chance::Chance;
use crate::settings::Group;

/// A sound that is playing.
pub type Voice = u64;

/// Something to play.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Play {
    pub file: u32,
    pub group: Group,
    /// From 0 to 1.
    pub loudness: f32,
    /// How fast, where 1 is as in the file.
    pub pitch: f32,
    pub repeats: bool,
    /// Milliseconds until it is as loud as it should be.
    pub fade: u32,
}

pub trait Speaker {
    /// `None` when it cannot be played, or when there are already too many.
    fn play(&mut self, play: Play) -> Option<Voice>;
    fn set_loudness(&mut self, voice: Voice, loudness: f32, fade: u32);
    fn stop(&mut self, voice: Voice, fade: u32);
    /// Also while it gets quieter to stop.
    fn is_playing(&self, voice: Voice) -> bool;
    fn set_volume(&mut self, group: Group, volume: f32);
}

/// What everything that plays by itself is given.
pub struct Hall<'a> {
    pub sounds: &'a Sounds,
    pub speaker: &'a mut dyn Speaker,
    pub chance: &'a mut Chance,
    /// In milliseconds.
    pub now: u64,
}

impl Hall<'_> {
    /// Plays one of the numbers of the game with its variations.
    pub fn play_effect(&mut self, id: u32, group: Group, loudness: f32) -> Option<Voice> {
        let effect = self.sounds.effect(id)?;
        let loudness = loudness * self.chance.part(effect.volume);
        let (pitch, file) = (self.chance.part(effect.pitch), self.chance.one_of(&effect.files)?);
        if loudness <= 0.0 || pitch <= 0.0 {
            return None;
        }
        self.speaker.play(Play { file, group, loudness, pitch, repeats: false, fade: 0 })
    }

    pub fn repeat(&mut self, file: u32, loudness: f32, fade: u32) -> Option<Voice> {
        let play = Play { file, group: Group::Ambience, loudness, pitch: 1.0, repeats: true, fade };
        self.speaker.play(play)
    }
}
