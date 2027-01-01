// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the interface asks to be heard. It only says the numbers; who draws it also plays them.

use super::Interface;

use crate::style::{Sounds, State};

/// Nobody hears more than these at once.
const MOST_SOUNDS: usize = 8;

/// What was asked for, and what still waits for something.
#[derive(Default)]
pub(super) struct Asked {
    sounds: Vec<u32>,
    /// Of the button that is held.
    release: Option<u32>,
    /// Windows that opened, and do not have their styles yet.
    opened: Vec<usize>,
}

impl Interface {
    /// What is to be heard since the last time.
    pub fn take_sounds(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.asked.sounds)
    }

    /// It is heard with the next ones.
    pub fn sound(&mut self, sound: u32) {
        if self.asked.sounds.len() < MOST_SOUNDS && !self.asked.sounds.contains(&sound) {
            self.asked.sounds.push(sound);
        }
    }

    /// Something was pressed: a button, or one of the two of a scroll bar.
    pub(super) fn sound_press(&mut self, node: usize, of: impl Fn(&Sounds) -> Option<(u32, u32)>) {
        let is_disabled = self.nodes.above(node).any(|node| self.nodes[node].state.has(State::DISABLED));
        let found = self.nodes.above(node).find_map(|node| of(&self.nodes[node].style.sounds));
        if let Some((press, release)) = found.filter(|_| !is_disabled) {
            self.asked.release = Some(release);
            self.sound(press);
        }
    }

    /// Also when it is released somewhere else, where it is not a click.
    pub(super) fn sound_release(&mut self) {
        if let Some(release) = self.asked.release.take() {
            self.sound(release);
        }
    }

    pub(super) fn remember_opened(&mut self, node: usize) {
        self.asked.opened.push(node);
    }

    /// The windows were already there, and only have other files.
    pub(super) fn forget_opened(&mut self) {
        self.asked.opened.clear();
    }

    /// Called when the windows have their styles.
    pub(super) fn sound_opened(&mut self) {
        let opened = std::mem::take(&mut self.asked.opened);
        let still_there = self.windows();
        for node in opened.into_iter().filter(|node| still_there.iter().any(|(_, window)| window == node)) {
            if let Some(sound) = self.nodes[node].style.sounds.open {
                self.sound(sound);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    use kinetix_render::Fonts;

    use super::*;
    use crate::{Library, Store};

    #[test]
    fn a_window_and_its_buttons_are_heard() {
        let project = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let library = Library::load(&project.join("interface"), &project.join("locales")).unwrap();
        let mut interface = Interface::new(library.clone(), Rc::new(RefCell::new(Store::default())), "en");
        let mut fonts = Fonts::load(&[]);
        interface.open("login").unwrap();
        interface.update(&mut fonts);
        assert_eq!(interface.take_sounds(), [2785]);
        interface.reload(library).unwrap();
        interface.update(&mut fonts);
        assert_eq!(interface.take_sounds(), [0; 0]);

        let area = interface.area("#enter").unwrap();
        interface.pointer_moved(area.x + 5.0, area.y + 5.0);
        interface.pointer_pressed();
        assert_eq!(interface.take_sounds(), [2774]);
        interface.pointer_moved(0.0, 0.0);
        interface.pointer_released();
        assert_eq!(interface.take_sounds(), [2775]);
        interface.pointer_pressed();
        interface.pointer_released();
        assert_eq!(interface.take_sounds(), [0; 0]);
    }
}
