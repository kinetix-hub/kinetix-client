// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;

use kinetix_protocol::{Container, Inside};

use crate::Mismatch;

/// The number of a window goes in half a byte when the client points to what is in it.
pub const MOST_CONTAINERS: u8 = 16;
/// There may be more things than the server counted.
pub const UNCOUNTED: u16 = u16::MAX;

/// The containers that are open, by the number of their windows.
#[derive(Debug, Default)]
pub struct Containers(BTreeMap<u8, Container>);

impl Containers {
    pub fn get(&self, window: u8) -> Option<&Container> {
        self.0.get(&window)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Container> {
        self.0.values()
    }

    /// Where another one can be opened. The last one is used again when all are taken.
    pub fn free_window(&self) -> u8 {
        (0..MOST_CONTAINERS).find(|window| !self.0.contains_key(window)).unwrap_or(MOST_CONTAINERS - 1)
    }

    pub(crate) fn open(&mut self, container: &Container) -> Result<(), Mismatch> {
        if container.window >= MOST_CONTAINERS {
            return Err(Mismatch::NoContainer(container.window));
        }
        self.0.insert(container.window, container.clone());
        Ok(())
    }

    /// The server also answers so to who closes one that already was.
    pub(crate) fn close(&mut self, window: u8) {
        self.0.remove(&window);
    }

    pub(crate) fn change(&mut self, window: u8, change: &Inside) -> Result<(), Mismatch> {
        let container = self.0.get_mut(&window).ok_or(Mismatch::NoContainer(window))?;
        let (Inside::Added(index, _) | Inside::Changed(index, _) | Inside::Removed(index, _)) = *change;
        let page = usize::from(container.capacity);
        let place = index.checked_sub(container.first).map(usize::from);
        let here = place.filter(|&place| place < container.items.len());
        let nothing = Mismatch::NothingInside { window, index };
        match change {
            Inside::Added(_, item) => {
                container.total = container.total.saturating_add(1);
                // What comes before this page would push the last thing of the page before into it, which is not known.
                let place = place.ok_or(nothing)?;
                if place < page {
                    container.items.insert(place.min(container.items.len()), item.clone());
                    container.items.truncate(page);
                }
            }
            Inside::Changed(_, item) => {
                let place = here.ok_or(nothing)?;
                if let Some(old) = container.items.get_mut(place) {
                    old.clone_from(item);
                }
            }
            Inside::Removed(_, next) => {
                if container.total < UNCOUNTED {
                    container.total = container.total.saturating_sub(1);
                }
                match here {
                    Some(place) => {
                        container.items.remove(place);
                        container.items.extend(next.clone());
                        container.items.truncate(page);
                    }
                    // Of another page.
                    None if container.has_pages && place.is_some() => {}
                    None => return Err(nothing),
                }
            }
        }
        Ok(())
    }
}
