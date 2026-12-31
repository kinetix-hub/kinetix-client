// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Makes the sounds in the device of the system.

mod files;
mod ogg;
mod output;
mod tone;

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use kinetix_assets::Sounds;
use kira::track::{MainTrackBuilder, TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Capacities, Decibels, Tween};

use crate::player::MOST_VOICES;
use crate::settings::Group;
use crate::speaker::{Play, Speaker, Voice};
use files::{Files, Source};
pub use output::names;
use output::{Output, Wanted};
use tone::{Feeder, Knob, Tone};

/// How often the long sounds are filled. They have some seconds in advance.
const FILL: u64 = 700;
/// The device rests when nothing was heard for this long.
const REST: u64 = 5000;
/// Long sounds that stop are still heard for a moment, and new ones come before that.
const MORE: usize = 16;

struct Playing {
    knob: Arc<Knob>,
    /// Only the long ones, which are read while they play.
    feeder: Option<Feeder>,
}

pub struct Device {
    sounds: Arc<Sounds>,
    files: Files,
    manager: AudioManager<Output>,
    tracks: BTreeMap<Group, TrackHandle>,
    playing: BTreeMap<Voice, Playing>,
    last: Voice,
    quiet_since: Option<u64>,
    /// Files that cannot be heard are told once.
    bad: HashSet<u32>,
    tells: bool,
}

impl Device {
    /// The one with this name, or the one of the system. `lost` is called from another thread when it goes away.
    pub fn open(
        sounds: Arc<Sounds>,
        name: Option<&str>,
        tells: bool,
        lost: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        let most = Group::ALL.len();
        let mut manager = AudioManager::<Output>::new(AudioManagerSettings {
            capacities: Capacities {
                sub_track_capacity: most,
                send_track_capacity: 0,
                clock_capacity: 0,
                modulator_capacity: 0,
                listener_capacity: 0,
            },
            main_track_builder: MainTrackBuilder::new().sound_capacity(0),
            internal_buffer_size: 128,
            backend_settings: Wanted { name: name.map(str::to_owned), lost: Box::new(lost) },
        })?;
        let mut tracks = BTreeMap::new();
        for group in Group::ALL {
            let builder = TrackBuilder::new().sound_capacity(MOST_VOICES + MORE).sub_track_capacity(0);
            let track = manager.add_sub_track(builder).map_err(|error| error.to_string())?;
            tracks.insert(group, track);
        }
        Ok(Self {
            sounds,
            files: Files::default(),
            manager,
            tracks,
            playing: BTreeMap::new(),
            last: 0,
            quiet_since: None,
            bad: HashSet::new(),
            tells,
        })
    }

    /// Reads more of the long sounds. Returns when to come again.
    pub fn tend(&mut self, now: u64) -> Option<u64> {
        self.playing.retain(|_, playing| !playing.knob.is_over());
        let mut fills = false;
        for feeder in self.playing.values_mut().filter_map(|playing| playing.feeder.as_mut()) {
            fills |= feeder.fill();
        }
        if !self.playing.is_empty() {
            self.quiet_since = None;
            // The ones that are not filled end by themselves, and are looked for to let the device rest.
            return Some(now + if fills { FILL } else { REST });
        }
        let at = *self.quiet_since.get_or_insert(now) + REST;
        if now < at {
            return Some(at);
        }
        self.manager.backend_mut().rest();
        None
    }

    fn begin(&mut self, play: Play) -> Result<Voice, String> {
        let source = self.files.open(&self.sounds, play.file)?;
        let knob = Arc::new(Knob::new(play.loudness, play.fade));
        let (tone, feeder) = match source {
            Source::Short(short) => (Tone::short(&short, play, knob.clone()), None),
            Source::Long(long) => {
                let (tone, feeder) = Tone::long(long, play, knob.clone());
                (tone, Some(feeder))
            }
        };
        let track = self.tracks.get_mut(&play.group).ok_or("there is no such group")?;
        track.play(tone).map_err(|error| error.to_string())?;
        self.manager.backend_mut().wake()?;
        self.last += 1;
        self.quiet_since = None;
        self.playing.insert(self.last, Playing { knob, feeder });
        Ok(self.last)
    }
}

impl Speaker for Device {
    fn play(&mut self, play: Play) -> Option<Voice> {
        self.playing.retain(|_, playing| !playing.knob.is_over());
        if self.playing.len() >= MOST_VOICES || self.bad.contains(&play.file) {
            return None;
        }
        let voice = self.begin(play);
        if let Err(error) = &voice {
            self.bad.insert(play.file);
            eprintln!("the sound {} is not heard: {error}", play.file);
        } else if self.tells {
            println!("sound {} of {:?} at {:.2}", play.file, play.group, play.loudness);
        }
        voice.ok()
    }

    fn set_loudness(&mut self, voice: Voice, loudness: f32, fade: u32) {
        if let Some(playing) = self.playing.get(&voice) {
            playing.knob.turn(loudness, fade);
        }
    }

    fn stop(&mut self, voice: Voice, fade: u32) {
        if let Some(playing) = self.playing.get(&voice) {
            playing.knob.stop(fade);
        }
    }

    fn is_playing(&self, voice: Voice) -> bool {
        self.playing.get(&voice).is_some_and(|playing| !playing.knob.is_over())
    }

    fn set_volume(&mut self, group: Group, volume: f32) {
        if let Some(track) = self.tracks.get_mut(&group) {
            let decibels = if volume > 0.0 { Decibels(20.0 * volume.log10()) } else { Decibels::SILENCE };
            track.set_volume(decibels, Tween::default());
        }
    }
}
