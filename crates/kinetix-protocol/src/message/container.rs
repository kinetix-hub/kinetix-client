// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Containers that are open: bags, chests, corpses and what lies on a tile.

use super::{Item, ItemTypes, Message, Messages, Result};

/// A container that was opened, or shown again.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Container {
    /// Which of the windows it is in.
    pub window: u8,
    /// The container itself.
    pub item: Item,
    pub name: String,
    /// Places in it, or in each of its pages.
    pub capacity: u8,
    /// Whether it is inside another one that can be opened.
    pub has_parent: bool,
    /// Whether the depot can be searched from it.
    pub has_search: bool,
    /// Whether things can be put in it and taken from it.
    pub can_change: bool,
    pub has_pages: bool,
    /// How many things are in all the pages. The greatest number means that there may be more.
    pub total: u16,
    /// The first one of this page.
    pub first: u16,
    pub items: Vec<Item>,
    /// Kinds of things that can be chosen to be seen, and which one is.
    pub filter: u8,
    pub filters: Vec<(u8, String)>,
    pub can_sort: bool,
    /// Whether what is in it can go to the containers that the player chose for each kind of thing.
    pub can_distribute: bool,
}

/// Something about one of the things inside. The number counts from the first page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inside {
    Added(u16, Item),
    Changed(u16, Item),
    /// With the one that came into view at the end of the page.
    Removed(u16, Option<Item>),
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn container(&mut self) -> Result<Message> {
        let window = self.input.u8()?;
        let (item, name, capacity) = (self.item()?, self.input.text()?, self.input.u8()?);
        let input = &mut self.input;
        let (has_parent, has_search) = (input.flag()?, input.flag()?);
        let (can_change, has_pages) = (input.flag()?, input.flag()?);
        let (total, first, count) = (input.u16()?, input.u16()?, input.u8()?);
        let items = (0..count).map(|_| self.item()).collect::<Result<_>>()?;
        let (filter, count) = (self.input.u8()?, self.input.u8()?);
        let filters = (0..count).map(|_| Ok((self.input.u8()?, self.input.text()?))).collect::<Result<_>>()?;
        Ok(Message::Container(Box::new(Container {
            window,
            item,
            name,
            capacity,
            has_parent,
            has_search,
            can_change,
            has_pages,
            total,
            first,
            items,
            filter,
            filters,
            can_sort: self.input.flag()?,
            can_distribute: self.input.flag()?,
        })))
    }

    pub(super) fn inside(&mut self, code: u8) -> Result<Message> {
        let (window, index) = (self.input.u8()?, self.input.u16()?);
        let change = match code {
            0x70 => Inside::Added(index, self.item()?),
            0x71 => Inside::Changed(index, self.item()?),
            _ if self.input.clone().u16()? == 0 => {
                self.input.u16()?;
                Inside::Removed(index, None)
            }
            _ => Inside::Removed(index, Some(self.item()?)),
        };
        Ok(Message::Inside { window, change })
    }
}
