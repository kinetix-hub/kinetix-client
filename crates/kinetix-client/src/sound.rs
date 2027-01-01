// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is heard: brings the sounds of the game, of the chat and of the interface to the ones who play them.

mod around;
mod chat;

use std::path::Path;
use std::sync::Arc;

use kinetix_assets::Sounds;
use kinetix_audio::{Audio, Heard, Nearby, Settings, State as Device};
use kinetix_core::{Position, SoundSource};
use kinetix_protocol::{Effect, Message};
use kinetix_state::State;
use kinetix_ui::Value;

use crate::stage::Stage;
use crate::talk::Talk;

pub use chat::group_of;

const DATA: &str = "sound";
const MASTER: &str = "options.sound.master";
/// When the volume was already zero and nobody knows how it was.
const LOUDEST: f64 = 100.0;
/// The one of a private message without a tab. The official client has no bot, so the choice is ours.
const WARNING: u32 = 2783;
/// What came from the server and waits for the place of the character. Nobody hears so many.
const MOST_WAITING: usize = 64;

/// Something that happened in a place.
struct There {
    at: Position,
    sound: u32,
    source: SoundSource,
    is_late: bool,
}

/// Silent without the files of the sounds.
#[derive(Default)]
pub struct Sound {
    playing: Option<(Audio, Arc<Sounds>)>,
    /// What was last told to who plays.
    settings: Option<Settings>,
    device: Option<String>,
    music: Option<u32>,
    around: Vec<Nearby>,
    /// What the options were last told.
    told: Option<Device>,
    waiting: Vec<There>,
    /// The one of the place, as the server says.
    ambience: u32,
    place_music: u32,
    is_in_game: bool,
    is_page_open: bool,
    /// The volume of everything before it was turned off by a key.
    before: Option<f64>,
}

impl Sound {
    /// `changed` is called from another thread when a device comes or goes.
    pub fn open(folder: &Path, tells: bool, changed: impl Fn() + Send + 'static) -> Self {
        let sounds = match Sounds::open(folder) {
            Ok(sounds) => Arc::new(sounds),
            Err(error) => {
                println!("there is no sound: {error}");
                return Self::default();
            }
        };
        match Audio::start(sounds.clone(), tells, changed) {
            Ok(audio) => Self { playing: Some((audio, sounds)), ..Self::default() },
            Err(error) => {
                eprintln!("the sounds could not begin: {error}");
                Self::default()
            }
        }
    }

    /// A message of the server. What it does is heard at the next `look`, when it is known where the character is.
    pub fn hear(&mut self, message: &Message, talk: Option<&Talk>) {
        let Some((audio, _)) = &self.playing else { return };
        match message {
            Message::Effects(effects) if self.is_in_game => {
                for effect in effects {
                    if let Effect::Sound { at, sound, source, is_late } = *effect
                        && self.waiting.len() < MOST_WAITING
                    {
                        self.waiting.push(There { at, sound: sound.into(), source, is_late });
                    }
                }
            }
            Message::Heard(sound) if self.is_in_game => audio.play([Heard::here((*sound).into())]),
            Message::Speech(speech) if self.is_in_game => {
                if let Some(heard) = talk.and_then(|talk| chat::heard(speech, talk)) {
                    audio.play([heard]);
                }
            }
            Message::Ambience(place) => {
                self.ambience = (*place).into();
                if self.is_in_game {
                    audio.set_ambience(self.ambience);
                }
            }
            Message::Music(music) => self.place_music = (*music).into(),
            _ => {}
        }
    }

    /// Something of the game changed.
    pub fn look(&mut self, state: &State) {
        let Some((audio, sounds)) = &self.playing else { return };
        let waiting = std::mem::take(&mut self.waiting);
        let Some(center) = state.map().center().filter(|_| self.is_in_game) else { return };
        if !waiting.is_empty() {
            audio.play(waiting.into_iter().map(|there| Heard {
                sound: there.sound,
                source: there.source,
                steps: around::steps(center, there.at),
                chat: None,
                is_late: there.is_late,
            }));
        }
        let around = around::nearby(state.map(), sounds);
        if self.around != around {
            audio.set_nearby(around.clone());
            self.around = around;
        }
    }

    /// The bot stopped by itself.
    pub fn warn(&self) {
        if let Some((audio, _)) = &self.playing {
            audio.play([Heard::here(WARNING)]);
        }
    }

    /// The character is seen in the game.
    pub fn enter(&mut self) {
        self.is_in_game = true;
        if let Some((audio, _)) = &self.playing {
            audio.set_ambience(self.ambience);
        }
    }

    pub fn leave(&mut self) {
        (self.is_in_game, self.ambience, self.place_music) = (false, 0, 0);
        self.around.clear();
        self.waiting.clear();
        if let Some((audio, _)) = &self.playing {
            audio.set_ambience(0);
            audio.set_nearby(Vec::new());
        }
    }

    /// The window is gone, and the client only waits for the server.
    pub fn close(&mut self) {
        self.playing = None;
    }

    /// Turns everything off, or as it was before.
    /// ASSUMED(15.40): the official client was not seen doing it; here the volume of the options shows it.
    pub fn toggle(&mut self, stage: &mut Stage) {
        let now = stage.number(MASTER).unwrap_or_default();
        let next = if now > 0.0 { 0.0 } else { self.before.take().unwrap_or(LOUDEST) };
        self.before = (now > 0.0).then_some(now);
        stage.change(MASTER, next.into());
    }

    /// Follows the options, and plays what the interface asked for.
    pub fn update(&mut self, stage: &mut Stage) {
        let asked = stage.interface.take_sounds();
        let Some((audio, sounds)) = &self.playing else {
            if self.told.is_none() {
                self.told = Some(Device::default());
                stage.change(DATA, data(&Device::default()));
            }
            return;
        };
        let choices = &stage.choices;
        if self.device.as_ref() != Some(&choices.sound_device) {
            self.device = Some(choices.sound_device.clone());
            audio.choose_device(self.device.clone().filter(|name| !name.is_empty()));
        }
        if self.settings != Some(choices.sound) {
            self.settings = Some(choices.sound);
            audio.follow(choices.sound);
        }
        let music = if self.is_in_game { self.place_music } else { sounds.title().unwrap_or_default() };
        if self.music != Some(music) {
            self.music = Some(music);
            audio.set_music(music);
        }
        if !asked.is_empty() {
            audio.play(asked.into_iter().map(Heard::here));
        }
        // A headset may have come since the last time.
        let is_page_open = stage.interface.is_open("options") && stage.text("options.page") == "sound";
        if is_page_open && !self.is_page_open {
            audio.look_for_devices();
        }
        self.is_page_open = is_page_open;
        let state = audio.state();
        if self.told.as_ref() != Some(&state) {
            if let Some(problem) =
                state.problem.as_ref().filter(|_| self.told.as_ref().is_none_or(|told| told.problem != state.problem))
            {
                eprintln!("the sounds are not heard: {problem}");
            }
            stage.change(DATA, data(&state));
            self.told = Some(state);
        }
    }
}

/// What the page of the sound shows. The first device is the one of the system, without a name.
fn data(state: &Device) -> Value {
    let devices = std::iter::once("").chain(state.devices.iter().map(String::as_str));
    Value::map([
        ("ready", (!state.devices.is_empty()).into()),
        ("devices", Value::List(devices.map(|name| Value::Text(name.to_owned())).collect())),
    ])
}

#[cfg(test)]
mod tests;
