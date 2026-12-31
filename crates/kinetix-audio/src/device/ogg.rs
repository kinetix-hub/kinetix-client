// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Reads a sound of the game, some of it at a time.

use std::fs::File;
use std::path::{Path, PathBuf};

use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoder;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;

/// The left and the right.
pub type Sample = [i16; 2];

pub struct Ogg {
    path: PathBuf,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    /// Samples in a second.
    pub rate: u32,
    sides: Vec<Vec<i16>>,
}

impl Ogg {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|error| error.to_string())?;
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let format = symphonia::default::get_probe()
            .probe(&Hint::default(), stream, Default::default(), Default::default())
            .map_err(|error| error.to_string())?;
        let track = format.default_track(TrackType::Audio).ok_or("it has no sound")?;
        let Some(CodecParameters::Audio(parameters)) = &track.codec_params else {
            return Err("it has no sound".into());
        };
        let rate =
            parameters.sample_rate.filter(|rate| (8_000..=192_000).contains(rate)).ok_or("its speed is unknown")?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(parameters, &Default::default())
            .map_err(|error| error.to_string())?;
        let track = track.id;
        Ok(Self { path: path.to_owned(), format, decoder, track, rate, sides: Vec::new() })
    }

    /// Adds some more samples. Returns false when there are no more.
    pub fn read(&mut self, samples: &mut Vec<Sample>) -> Result<bool, String> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) if packet.track_id == self.track => packet,
                Ok(Some(_)) => continue,
                Ok(None) => return Ok(false),
                Err(error) => return Err(error.to_string()),
            };
            match self.decoder.decode(&packet) {
                Ok(buffer) => buffer.copy_to_vecs_planar(&mut self.sides),
                // A small piece that is wrong is skipped.
                Err(Error::DecodeError(_)) => continue,
                Err(error) => return Err(error.to_string()),
            }
            let Some(left) = self.sides.first() else { continue };
            // One side alone is heard in both.
            let right = self.sides.get(1).unwrap_or(left);
            samples.extend(left.iter().zip(right).map(|(left, right)| [*left, *right]));
            return Ok(true);
        }
    }

    /// Begins again.
    pub fn rewind(&mut self) -> Result<(), String> {
        let again = Self::open(&self.path)?;
        self.format = again.format;
        self.decoder = again.decoder;
        self.track = again.track;
        Ok(())
    }
}
