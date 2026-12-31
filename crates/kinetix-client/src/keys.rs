// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What each key does in the game. Keys are known by their place, so the numbers walk with or without Num Lock.

use kinetix_core::Way;
use winit::keyboard::KeyCode;

/// Where a key walks to.
pub fn way(key: KeyCode) -> Option<Way> {
    Some(match key {
        KeyCode::ArrowUp | KeyCode::Numpad8 => Way::North,
        KeyCode::ArrowRight | KeyCode::Numpad6 => Way::East,
        KeyCode::ArrowDown | KeyCode::Numpad2 => Way::South,
        KeyCode::ArrowLeft | KeyCode::Numpad4 => Way::West,
        KeyCode::Numpad9 => Way::NorthEast,
        KeyCode::Numpad3 => Way::SouthEast,
        KeyCode::Numpad1 => Way::SouthWest,
        KeyCode::Numpad7 => Way::NorthWest,
        _ => return None,
    })
}

/// Where a letter walks to with the chat turned off, as the official client sets.
pub fn letter_way(key: KeyCode) -> Option<Way> {
    Some(match key {
        KeyCode::KeyW => Way::North,
        KeyCode::KeyD => Way::East,
        KeyCode::KeyS => Way::South,
        KeyCode::KeyA => Way::West,
        KeyCode::KeyE => Way::NorthEast,
        KeyCode::KeyC => Way::SouthEast,
        KeyCode::KeyZ => Way::SouthWest,
        KeyCode::KeyQ => Way::NorthWest,
        _ => return None,
    })
}
