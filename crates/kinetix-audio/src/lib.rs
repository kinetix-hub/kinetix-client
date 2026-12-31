// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is heard: the sounds of the game, the ambience of each place and the music. Everything runs in its own thread;
//! the rest of the client only says what happened and where the player is.

mod ambience;
mod audio;
mod chance;
mod device;
mod music;
mod nearby;
mod player;
mod settings;
mod speaker;

pub use audio::{Audio, State};
pub use nearby::Nearby;
pub use player::Heard;
pub use settings::{Battle, Chat, ChatSounds, CreatureSounds, Group, Settings};

/// How loud something is from so many steps away: a tenth less for each one.
fn loudness(steps: u32) -> f32 {
    1.0 - steps.min(10) as f32 / 10.0
}

/// The one that comes first, when there is any.
fn sooner(one: Option<u64>, other: Option<u64>) -> Option<u64> {
    [one, other].into_iter().flatten().min()
}
