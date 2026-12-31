// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Decides what plays at each moment.

use std::sync::Arc;

use kinetix_assets::Sounds;
use kinetix_core::SoundSource;

use crate::ambience::Ambience;
use crate::chance::Chance;
use crate::music::Music;
use crate::nearby::{Nearby, Things};
use crate::settings::{Chat, Group, Settings};
use crate::speaker::{Hall, Speaker};
use crate::{loudness, sooner};

/// As in the official client: how many are heard at the same time.
pub const MOST_VOICES: usize = 64;
/// ASSUMED(15.40): this number is in the official client, but where it is used was not found.
const LATE: u64 = 250;

/// Something that happened and is heard once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heard {
    pub sound: u32,
    pub source: SoundSource,
    /// Zero also when it has no place.
    pub steps: u32,
    /// For what comes from the chat.
    pub chat: Option<Chat>,
    pub is_late: bool,
}

impl Heard {
    /// One that the client itself makes.
    pub fn here(sound: u32) -> Self {
        Self { sound, source: SoundSource::World, steps: 0, chat: None, is_late: false }
    }
}

/// What the rest of the client said since the last time.
#[derive(Default)]
pub struct Inbox {
    pub settings: Option<Settings>,
    pub ambience: Option<u32>,
    pub nearby: Option<Vec<Nearby>>,
    pub music: Option<u32>,
    pub heard: Vec<Heard>,
}

impl Inbox {
    /// The same sound from many places at once is only the nearest.
    pub fn hear(&mut self, heard: Heard) {
        let same = |one: &&mut Heard| Heard { steps: heard.steps, ..**one } == heard;
        if let Some(one) = self.heard.iter_mut().find(same) {
            one.steps = one.steps.min(heard.steps);
        } else if self.heard.len() < MOST_VOICES {
            self.heard.push(heard);
        }
    }
}

pub struct Player {
    sounds: Arc<Sounds>,
    settings: Settings,
    /// The speaker has other volumes than the settings.
    has_new_volumes: bool,
    chance: Chance,
    ambience: Ambience,
    things: Things,
    music: Music,
    heard: Vec<Heard>,
    late: Vec<(u64, Heard)>,
}

impl Player {
    pub fn new(sounds: Arc<Sounds>, chance: Chance) -> Self {
        Self {
            sounds,
            settings: Settings::default(),
            has_new_volumes: true,
            chance,
            ambience: Ambience::default(),
            things: Things::default(),
            music: Music::default(),
            heard: Vec::new(),
            late: Vec::new(),
        }
    }

    pub fn receive(&mut self, inbox: Inbox) {
        if let Some(settings) = inbox.settings {
            self.has_new_volumes = true;
            self.settings = settings;
        }
        self.ambience.wanted = inbox.ambience.unwrap_or(self.ambience.wanted);
        self.things.around = inbox.nearby.unwrap_or_else(|| std::mem::take(&mut self.things.around));
        self.music.wanted = inbox.music.unwrap_or(self.music.wanted);
        self.heard = inbox.heard;
    }

    /// Whether anything can be heard at all.
    pub fn is_on(&self) -> bool {
        self.settings.master > 0.0
    }

    /// Plays what has to begin and stops what has to end. Returns when to look again.
    pub fn update(&mut self, now: u64, speaker: &mut dyn Speaker) -> Option<u64> {
        let settings = &self.settings;
        if std::mem::take(&mut self.has_new_volumes) {
            Group::ALL.into_iter().for_each(|group| speaker.set_volume(group, settings.volume(group)));
        }
        let mut hall = Hall { sounds: &self.sounds, speaker, chance: &mut self.chance, now };
        for heard in self.heard.drain(..) {
            if heard.is_late && self.late.len() < MOST_VOICES {
                self.late.push((now + LATE, heard));
            } else {
                once(&mut hall, settings, heard);
            }
        }
        self.late.retain(|(due, heard)| {
            if *due <= now {
                once(&mut hall, settings, *heard);
            }
            *due > now
        });
        let ambience = self.ambience.update(&mut hall, settings.is_heard(Group::Ambience));
        self.things.update(&mut hall, settings.is_heard(Group::Ambience));
        let music = self.music.update(&mut hall, settings.is_heard(Group::Music), settings.anthem);
        let late = self.late.iter().map(|(due, _)| *due).min();
        sooner(sooner(ambience, music), late)
    }

    /// Nothing plays any more. What goes on, goes on again with the next speaker.
    pub fn forget(&mut self) {
        self.has_new_volumes = true;
        self.heard.clear();
        self.late.clear();
        self.ambience.forget();
        self.things.forget();
        self.music.forget();
    }
}

fn once(hall: &mut Hall<'_>, settings: &Settings, heard: Heard) {
    let group =
        hall.sounds.effect(heard.sound).and_then(|sound| settings.group_of(sound.kind, heard.source, heard.chat));
    if let Some(group) = group {
        hall.play_effect(heard.sound, group, loudness(heard.steps));
    }
}

#[cfg(test)]
mod tests;
