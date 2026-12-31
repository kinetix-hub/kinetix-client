// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! One sound as the thread of the device plays it. Nothing here waits, and nothing asks for memory.

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};

use kira::Frame;
use kira::info::Info;
use kira::sound::{Sound, SoundData};

use super::files::Short;
use super::ogg::{Ogg, Sample};
use crate::speaker::Play;

/// Samples in a piece of a long sound, and how many pieces wait to be played: almost three seconds.
const PIECE: usize = 16_384;
const PIECES: usize = 8;

/// How the thread of the sounds changes one that is playing.
pub struct Knob {
    loudness: AtomicU32,
    /// Milliseconds to go from one loudness to the other.
    fade: AtomicU32,
    stops: AtomicBool,
    is_over: AtomicBool,
}

impl Knob {
    pub fn new(loudness: f32, fade: u32) -> Self {
        Self {
            loudness: AtomicU32::new(loudness.to_bits()),
            fade: AtomicU32::new(fade),
            stops: AtomicBool::new(false),
            is_over: AtomicBool::new(false),
        }
    }

    pub fn turn(&self, loudness: f32, fade: u32) {
        self.fade.store(fade, Ordering::Relaxed);
        self.loudness.store(loudness.to_bits(), Ordering::Release);
    }

    pub fn stop(&self, fade: u32) {
        self.turn(0.0, fade);
        self.stops.store(true, Ordering::Release);
    }

    pub fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Acquire)
    }
}

enum Samples {
    /// Up to where it was played.
    Short(Arc<Short>, usize),
    Long {
        pieces: Receiver<Vec<Sample>>,
        /// Goes back to be filled again.
        spent: SyncSender<Vec<Sample>>,
        piece: Vec<Sample>,
        at: usize,
    },
}

enum Next {
    One(Sample),
    /// It was not read yet.
    Late,
    End,
}

impl Samples {
    fn next(&mut self, repeats: bool) -> Next {
        match self {
            Self::Short(short, at) => {
                if repeats && *at >= short.samples.len() {
                    *at = 0;
                }
                *at += 1;
                short.samples.get(*at - 1).map_or(Next::End, |sample| Next::One(*sample))
            }
            Self::Long { pieces, spent, piece, at } => {
                if *at >= piece.len() {
                    match pieces.try_recv() {
                        Ok(next) => {
                            // When nobody takes it back, the sound was already forgotten.
                            let _ = spent.try_send(std::mem::replace(piece, next));
                            *at = 0;
                        }
                        Err(TryRecvError::Empty) => return Next::Late,
                        Err(TryRecvError::Disconnected) => return Next::End,
                    }
                }
                *at += 1;
                piece.get(*at - 1).map_or(Next::Late, |sample| Next::One(*sample))
            }
        }
    }
}

/// A sound that plays.
pub struct Tone {
    samples: Samples,
    knob: Arc<Knob>,
    repeats: bool,
    /// Samples in a second.
    rate: f64,
    /// The one before, the two that the sound is between, and the one after.
    around: [Frame; 4],
    /// How far it is from the second to the third.
    between: f64,
    loudness: f32,
    is_over: bool,
}

impl Tone {
    pub fn short(short: &Arc<Short>, play: Play, knob: Arc<Knob>) -> Self {
        Self::new(Samples::Short(short.clone(), 0), short.rate, play, knob)
    }

    /// The other part has to be filled now and then.
    pub fn long(file: Ogg, play: Play, knob: Arc<Knob>) -> (Self, Feeder) {
        let (sender, pieces) = sync_channel(PIECES);
        let (spent, empty) = sync_channel(PIECES + 2);
        let rate = file.rate;
        let mut feeder =
            Feeder { file, repeats: play.repeats, pieces: Some(sender), empty, ready: None, rest: Vec::new() };
        feeder.fill();
        (Self::new(Samples::Long { pieces, spent, piece: Vec::new(), at: 0 }, rate, play, knob), feeder)
    }

    fn new(samples: Samples, rate: u32, play: Play, knob: Arc<Knob>) -> Self {
        Self {
            samples,
            knob,
            repeats: play.repeats,
            rate: f64::from(rate) * f64::from(play.pitch),
            around: [Frame::ZERO; 4],
            // The first three are still to come.
            between: 3.0,
            loudness: if play.fade == 0 { play.loudness } else { 0.0 },
            is_over: false,
        }
    }

    /// Goes to the next sample. Returns whether there was one.
    fn advance(&mut self) -> bool {
        match self.samples.next(self.repeats) {
            Next::One([left, right]) => {
                let part = |side: i16| f32::from(side) / 32_768.0;
                let [_, one, two, three] = self.around;
                self.around = [one, two, three, Frame::new(part(left), part(right))];
                self.between -= 1.0;
                true
            }
            Next::Late => false,
            Next::End => {
                self.is_over = true;
                false
            }
        }
    }
}

/// A smooth line through four samples, at a point between the two of the middle.
fn curve([before, one, two, after]: [Frame; 4], at: f32) -> Frame {
    let first = (two - before) * 0.5;
    let second = before - one * 2.5 + two * 2.0 - after * 0.5;
    let third = (after - before) * 0.5 + (one - two) * 1.5;
    ((third * at + second) * at + first) * at + one
}

impl Sound for Tone {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info<'_>) {
        let stops = self.knob.stops.load(Ordering::Acquire);
        let wanted = f32::from_bits(self.knob.loudness.load(Ordering::Acquire));
        let fade = self.knob.fade.load(Ordering::Relaxed).max(5) as f32 / 1000.0;
        // From nothing to everything in the time of the fade.
        let change = dt as f32 / fade;
        for frame in out {
            *frame = Frame::ZERO;
            if self.is_over {
                continue;
            }
            while self.between >= 1.0 && self.advance() {}
            if self.between >= 1.0 {
                continue;
            }
            self.loudness += (wanted - self.loudness).clamp(-change, change);
            *frame = curve(self.around, self.between as f32) * self.loudness;
            self.between += self.rate * dt;
        }
        self.is_over |= stops && self.loudness <= 0.0;
        if self.is_over {
            self.knob.is_over.store(true, Ordering::Release);
        }
    }

    fn finished(&self) -> bool {
        self.is_over
    }
}

impl SoundData for Tone {
    type Error = Infallible;
    type Handle = ();

    fn into_sound(self) -> Result<(Box<dyn Sound>, ()), Infallible> {
        Ok((Box::new(self), ()))
    }
}

/// Reads a long sound a little before it is heard.
pub struct Feeder {
    file: Ogg,
    repeats: bool,
    /// `None` when there is nothing more to read.
    pieces: Option<SyncSender<Vec<Sample>>>,
    empty: Receiver<Vec<Sample>>,
    /// The one that did not fit.
    ready: Option<Vec<Sample>>,
    /// What was read beyond the last piece.
    rest: Vec<Sample>,
}

impl Feeder {
    /// Returns whether it has to be filled again.
    pub fn fill(&mut self) -> bool {
        while self.pieces.is_some() {
            let piece = match self.ready.take() {
                Some(piece) => piece,
                None => self.next_piece(),
            };
            match self.pieces.as_ref().filter(|_| !piece.is_empty()).map(|pieces| pieces.try_send(piece)) {
                Some(Ok(())) => {}
                Some(Err(TrySendError::Full(piece))) => {
                    self.ready = Some(piece);
                    return true;
                }
                Some(Err(TrySendError::Disconnected(_))) | None => self.pieces = None,
            }
        }
        false
    }

    /// Empty at the end.
    fn next_piece(&mut self) -> Vec<Sample> {
        let mut piece = self.empty.try_recv().unwrap_or_default();
        piece.clear();
        piece.append(&mut self.rest);
        // Whether something was read since it began, so that an empty file does not begin forever.
        let mut goes_on = true;
        while piece.len() < PIECE {
            // One that is cut in the middle ends there.
            if self.file.read(&mut piece).unwrap_or(false) {
                goes_on = true;
            } else if self.repeats && goes_on && self.file.rewind().is_ok() {
                goes_on = false;
            } else {
                return piece;
            }
        }
        self.rest.extend(piece.drain(PIECE..));
        piece
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIGH: i16 = 16_384;

    fn play(loudness: f32, pitch: f32, repeats: bool, fade: u32) -> Play {
        Play { file: 1, group: crate::settings::Group::World, loudness, pitch, repeats, fade }
    }

    fn short(count: usize) -> Arc<Short> {
        Arc::new(Short { samples: vec![[HIGH, -HIGH]; count].into(), rate: 1000 })
    }

    /// Plays so many milliseconds, one frame each.
    fn heard(tone: &mut Tone, count: usize) -> Vec<Frame> {
        let mut out = vec![Frame::ZERO; count];
        let info = kira::info::MockInfoBuilder::new().build();
        tone.process(&mut out, 0.001, &info);
        out
    }

    #[test]
    fn it_ends_after_its_samples_and_sooner_when_it_is_higher() {
        for (pitch, length) in [(1.0, 100), (2.0, 50)] {
            let knob = Arc::new(Knob::new(1.0, 0));
            let mut tone = Tone::short(&short(100), play(1.0, pitch, false, 0), knob.clone());
            let out = heard(&mut tone, 200);
            let loud = out.iter().filter(|frame| frame.left > 0.4).count();
            assert!(loud.abs_diff(length) <= 3, "{loud}");
            assert!(out.iter().all(|frame| (frame.left + frame.right).abs() < 0.001));
            assert!(tone.finished() && knob.is_over());
        }
    }

    #[test]
    fn it_gets_louder_and_quieter_little_by_little() {
        let knob = Arc::new(Knob::new(1.0, 100));
        let mut tone = Tone::short(&short(10), play(1.0, 1.0, true, 100), knob.clone());
        let out = heard(&mut tone, 100);
        assert!(out[1].left < 0.02 && out[50].left > 0.2 && out[50].left < 0.3 && out[99].left > 0.48);
        knob.stop(100);
        let out = heard(&mut tone, 50);
        assert!(out[49].left < 0.3 && !tone.finished());
        heard(&mut tone, 60);
        assert!(tone.finished());
    }

    #[test]
    fn a_long_one_waits_for_what_was_not_read_and_ends_with_the_file() {
        let (sender, pieces) = sync_channel(PIECES);
        let (spent, empty) = sync_channel(PIECES);
        let samples = Samples::Long { pieces, spent, piece: Vec::new(), at: 0 };
        let mut tone = Tone::new(samples, 1000, play(1.0, 1.0, false, 0), Arc::new(Knob::new(1.0, 0)));
        assert!(heard(&mut tone, 10).iter().all(|frame| *frame == Frame::ZERO) && !tone.finished());
        for _ in 0..2 {
            sender.try_send(vec![[HIGH, HIGH]; 10]).unwrap();
        }
        let loud = heard(&mut tone, 30).iter().filter(|frame| frame.left > 0.4).count();
        assert!((17..=20).contains(&loud), "{loud}");
        // The pieces go back to be used again.
        assert_eq!(empty.try_iter().count(), 2);
        assert!(!tone.finished());
        drop(sender);
        heard(&mut tone, 5);
        assert!(tone.finished());
    }
}
