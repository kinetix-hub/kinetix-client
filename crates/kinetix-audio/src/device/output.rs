// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The device of the system that the sounds go to.

use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{Device, ErrorKind, Stream, StreamConfig};
use kira::backend::{Backend, Renderer};

/// Far more than a computer has.
const MOST_DEVICES: usize = 32;

pub struct Wanted {
    pub name: Option<String>,
    pub lost: Box<dyn Fn() + Send>,
}

pub struct Output {
    device: Device,
    config: StreamConfig,
    lost: Option<Box<dyn Fn() + Send>>,
    stream: Option<Stream>,
    rests: bool,
}

impl Output {
    /// Nothing is asked of the device until something plays.
    pub fn rest(&mut self) {
        if !self.rests && self.stream.as_ref().is_some_and(|stream| stream.pause().is_ok()) {
            self.rests = true;
        }
    }

    pub fn wake(&mut self) -> Result<(), String> {
        if self.rests
            && let Some(stream) = &self.stream
        {
            stream.play().map_err(|error| error.to_string())?;
            self.rests = false;
        }
        Ok(())
    }
}

impl Backend for Output {
    type Settings = Wanted;
    type Error = String;

    fn setup(wanted: Wanted, _: usize) -> Result<(Self, u32), String> {
        let host = cpal::default_host();
        let named = wanted.name.and_then(|name| host.output_devices().ok()?.find(|device| name_of(device) == name));
        // One that is not there now, such as a headset, gives its place to the one of the system.
        let device = named.or_else(|| host.default_output_device()).ok_or("the system has no device for sounds")?;
        let config = device.default_output_config().map_err(|error| error.to_string())?.config();
        let rate = config.sample_rate;
        Ok((Self { device, config, lost: Some(wanted.lost), stream: None, rests: false }, rate))
    }

    fn start(&mut self, mut renderer: Renderer) -> Result<(), String> {
        let Some(lost) = self.lost.take() else { return Err("it already began".into()) };
        let channels = self.config.channels;
        let play = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
            renderer.on_start_processing();
            renderer.process(out, channels);
        };
        let failed = move |error: cpal::Error| {
            // The others pass, such as a moment in which the computer was too busy.
            if !matches!(error.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged) {
                lost();
            }
        };
        let stream =
            self.device.build_output_stream(self.config, play, failed, None).map_err(|error| error.to_string())?;
        stream.play().map_err(|error| error.to_string())?;
        self.stream = Some(stream);
        Ok(())
    }
}

fn name_of(device: &Device) -> String {
    device.description().map(|description| description.name().to_owned()).unwrap_or_default()
}

/// Every device of the system, once each.
pub fn names() -> Vec<String> {
    let Ok(devices) = cpal::default_host().output_devices() else { return Vec::new() };
    let mut names = Vec::new();
    for name in devices.take(MOST_DEVICES).map(|device| name_of(&device)) {
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}
