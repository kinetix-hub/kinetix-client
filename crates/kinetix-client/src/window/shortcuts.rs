// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What each key does when no field takes it.

use std::time::Instant;

use kinetix_script::GameCommand;
use kinetix_ui::Keyboard;
use winit::event::ElementState;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};

use super::{App, Shown};
use crate::keys;

impl App {
    pub(super) fn key(&mut self, events: &ActiveEventLoop, key: PhysicalKey, state: ElementState) {
        let PhysicalKey::Code(code) = key else { return };
        let is_letter_free = self.talk.is_none() || self.stage.text("chat-input.mode") == "off";
        let is_sort = code == KeyCode::KeyS && self.modifiers == ModifiersState::SHIFT;
        if is_sort && is_letter_free && state == ElementState::Pressed && self.map.is_some() {
            return self.containers.toggle_manual(&mut self.stage);
        }
        let letter = keys::letter_way(code).filter(|_| is_letter_free || state == ElementState::Released);
        if let Some(way) = keys::way(code).or(letter.filter(|_| !self.modifiers.alt_key())) {
            return match state {
                ElementState::Released => self.with_session(|session| session.release(way)),
                ElementState::Pressed if self.modifiers.control_key() && !way.is_diagonal() => {
                    self.with_session(|session| session.turn(way.facing()));
                }
                ElementState::Pressed if self.modifiers.is_empty() => {
                    self.minimap.give_up();
                    self.with_session(|session| session.press(way));
                }
                ElementState::Pressed => {}
            };
        }
        if state == ElementState::Released {
            return;
        }
        if (self.modifiers.control_key() ^ self.modifiers.alt_key())
            && !self.modifiers.shift_key()
            && let (Some(talk), Some((_, Shown::Session(session)))) = (&mut self.talk, &mut self.map)
        {
            talk.shortcut(code, self.modifiers.alt_key(), session);
            self.session_at = Some(Instant::now());
        }
        // Every key from F1 to F12 is of a button of the bars, as in the official client. These windows have others until
        // there is a menu.
        if self.modifiers.control_key() && self.modifiers.shift_key() {
            return match code {
                KeyCode::KeyO => self.toggle_window("options"),
                KeyCode::KeyI => self.toggle_window("inspector"),
                KeyCode::KeyM => {
                    if let Err(error) = self.toggle_second(events) {
                        eprintln!("the second window did not open: {error}");
                    }
                }
                _ => {}
            };
        }
        if self.modifiers.control_key() {
            if code == KeyCode::KeyB && self.map.is_some() {
                self.battle.toggle(&mut self.stage);
            }
            // The two keys that leave the game in the official.
            if matches!(code, KeyCode::KeyL | KeyCode::KeyQ) {
                self.left_at = Some(Instant::now());
                self.with_session(|session| {
                    session.leave();
                });
            }
            return;
        }
        if self.modifiers.alt_key() && code == KeyCode::KeyS {
            self.toggle_window("skills");
        }
    }

    /// The keys of the small map, that work also while the chat has the keyboard and go on while they are held.
    pub(super) fn moves_minimap(&mut self, code: KeyCode) -> bool {
        let is_free = self.map.is_some() && self.stage.interface.keyboard() != Keyboard::Interface;
        if self.modifiers != ModifiersState::ALT || !is_free {
            return false;
        }
        let command = match code {
            KeyCode::ArrowUp => GameCommand::ScrollMap(0, -1),
            KeyCode::ArrowDown => GameCommand::ScrollMap(0, 1),
            KeyCode::ArrowLeft => GameCommand::ScrollMap(-1, 0),
            KeyCode::ArrowRight => GameCommand::ScrollMap(1, 0),
            KeyCode::Home => GameCommand::ZoomMap(-1),
            KeyCode::End => GameCommand::ZoomMap(1),
            KeyCode::PageUp | KeyCode::PageDown => {
                self.minimap.move_floor(if code == KeyCode::PageUp { -1 } else { 1 });
                return true;
            }
            _ => return false,
        };
        self.minimap.obey(command, Instant::now(), &mut self.stage)
    }

    fn toggle_window(&mut self, window: &str) {
        if self.stage.interface.is_open(window) {
            self.stage.interface.close(window);
        } else if let Err(errors) = self.stage.interface.open(window) {
            errors.iter().for_each(|error| eprintln!("{error}"));
        }
    }
}
