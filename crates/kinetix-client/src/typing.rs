// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The keyboard and the quick presses of the mouse, as the interface understands them.

use std::time::{Duration, Instant};

use arboard::Clipboard;
use kinetix_ui::{Interface, Key, Keyboard};
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{KeyCode, ModifiersState, NamedKey, PhysicalKey};

use crate::keys;

const BLINK: Duration = Duration::from_millis(530);
const TWICE: Duration = Duration::from_millis(500);
/// How far the mouse can move between the two presses, in pixels.
const NEAR: f64 = 4.0;

#[derive(Default)]
pub struct Typing {
    blink_at: Option<Instant>,
    shown: bool,
    pub pointer: (f64, f64),
    pressed: Option<(Instant, (f64, f64))>,
}

impl Typing {
    /// Returns false when the key is not for the interface.
    pub fn key(&mut self, event: &KeyEvent, modifiers: ModifiersState, interface: &mut Interface) -> bool {
        let keyboard = interface.keyboard();
        let named = match event.logical_key {
            winit::keyboard::Key::Named(named) => named_key(named),
            _ => None,
        };
        if event.state == ElementState::Released {
            return false;
        }
        if keyboard == Keyboard::Game {
            return (modifiers - ModifiersState::SHIFT).is_empty()
                && named.is_some_and(|key| interface.key(key, modifiers.shift_key()));
        }
        let is_shared = keyboard == Keyboard::Shared;
        if is_shared
            && !modifiers.shift_key()
            && matches!(event.physical_key, PhysicalKey::Code(code) if keys::way(code).is_some())
        {
            return false;
        }
        if modifiers.alt_key() && !modifiers.control_key() {
            return !is_shared;
        }
        self.keep_shown(interface);
        // Together they are AltGr, which writes letters in many keyboards.
        if modifiers.control_key() && !modifiers.alt_key() {
            let is_known = matches!(event.physical_key, PhysicalKey::Code(code) if command(code, interface));
            return is_known || !is_shared;
        }
        if let Some(key) = named {
            return interface.key(key, modifiers.shift_key());
        }
        let text = event.text.as_ref().filter(|text| is_written(text));
        if let Some(text) = text {
            interface.write(text);
        }
        text.is_some() || !is_shared
    }

    pub fn write(&mut self, text: &str, interface: &mut Interface) {
        if is_written(text) {
            interface.write(text);
        }
    }

    /// The cursor does not blink while the player types.
    fn keep_shown(&mut self, interface: &mut Interface) {
        self.shown = true;
        self.blink_at = Some(Instant::now() + BLINK);
        interface.blink(true);
    }

    /// Blinks the cursor. Returns when to do it again, if there is one.
    pub fn blink(&mut self, interface: &mut Interface) -> Option<Instant> {
        if !interface.is_typing() {
            self.blink_at = None;
        } else if self.blink_at.is_none() {
            self.keep_shown(interface);
        } else if self.blink_at.is_some_and(|at| at <= Instant::now()) {
            self.shown = !self.shown;
            self.blink_at = Some(Instant::now() + BLINK);
            interface.blink(self.shown);
        }
        self.blink_at
    }

    pub fn press(&mut self, interface: &mut Interface) {
        let is_near = |(x, y): (f64, f64)| (x - self.pointer.0).hypot(y - self.pointer.1) <= NEAR;
        let is_second = self.pressed.take().is_some_and(|(at, place)| at.elapsed() <= TWICE && is_near(place));
        interface.pointer_pressed();
        if is_second {
            interface.pointer_pressed_twice();
        } else {
            self.pressed = Some((Instant::now(), self.pointer));
        }
        self.keep_shown(interface);
    }
}

/// A key such as F2 has no text, and writing nothing would erase what is chosen.
fn is_written(text: &str) -> bool {
    text.chars().any(|letter| !letter.is_control())
}

/// What Ctrl does with a text. False when the letter means nothing here.
fn command(code: KeyCode, interface: &mut Interface) -> bool {
    let known = EDITS.iter().find(|(_, letter)| code == *letter);
    known.is_some_and(|(name, _)| edit(name, interface))
}

/// What can be done with the text of a field, by its name in the menu and by its letter with Ctrl.
pub const EDITS: [(&str, KeyCode); 4] =
    [("cut", KeyCode::KeyX), ("copy", KeyCode::KeyC), ("paste", KeyCode::KeyV), ("select-all", KeyCode::KeyA)];

pub fn edit(name: &str, interface: &mut Interface) -> bool {
    match name {
        "select-all" => interface.select_all(),
        "copy" | "cut" => {
            let Some(text) = interface.selected() else { return true };
            let copied = Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text));
            if copied.is_ok() && name == "cut" {
                interface.write("");
            }
        }
        "paste" => {
            // It fails when what was copied is not text.
            if let Ok(text) = Clipboard::new().and_then(|mut clipboard| clipboard.get_text()) {
                interface.write(text.trim_end_matches(['\r', '\n']));
            }
        }
        _ => return false,
    }
    true
}

fn named_key(key: NamedKey) -> Option<Key> {
    Some(match key {
        NamedKey::ArrowLeft => Key::Left,
        NamedKey::ArrowRight => Key::Right,
        NamedKey::ArrowUp => Key::Up,
        NamedKey::ArrowDown => Key::Down,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Delete => Key::Delete,
        NamedKey::Tab => Key::Tab,
        NamedKey::Enter => Key::Enter,
        NamedKey::Escape => Key::Escape,
        _ => return None,
    })
}
