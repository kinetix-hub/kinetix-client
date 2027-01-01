// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The characters that the player wants to know about.

use std::collections::BTreeMap;

use kinetix_protocol::{Vip, VipGroup, VipNews, VipRequest};

/// More than any account can have.
const MOST: usize = 1000;

#[derive(Debug, Default)]
pub struct Vips {
    all: BTreeMap<u32, Vip>,
    groups: Vec<VipGroup>,
    free: u8,
    /// How often something of it changed.
    changes: u32,
}

impl Vips {
    pub fn iter(&self) -> impl Iterator<Item = &Vip> {
        self.all.values()
    }

    pub fn get(&self, number: u32) -> Option<&Vip> {
        self.all.get(&number)
    }

    pub fn is_listed(&self, name: &str) -> bool {
        self.iter().any(|vip| vip.name.eq_ignore_ascii_case(name))
    }

    pub fn groups(&self) -> &[VipGroup] {
        &self.groups
    }

    /// Groups that the player can still make.
    pub fn free(&self) -> u8 {
        self.free
    }

    pub fn changes(&self) -> u32 {
        self.changes
    }

    pub(crate) fn apply(&mut self, news: &VipNews) {
        match news {
            VipNews::Told(vip) => {
                if self.all.len() < MOST || self.all.contains_key(&vip.number) {
                    self.all.insert(vip.number, vip.clone());
                }
            }
            VipNews::Moved { number, state } => {
                if let Some(vip) = self.all.get_mut(number) {
                    vip.state = *state;
                }
            }
            VipNews::Groups { all, free } => {
                (self.groups, self.free) = (all.clone(), *free);
                // The number of a group that is gone may come back with another name.
                let is_known = |number: &u8| all.iter().any(|group| group.number == *number);
                self.all.values_mut().for_each(|vip| vip.groups.retain(is_known));
            }
        }
        self.changes = self.changes.wrapping_add(1);
    }

    /// The server does not tell again what the player itself changes.
    pub(crate) fn asked(&mut self, request: &VipRequest) {
        match request {
            VipRequest::Remove(number) => drop(self.all.remove(number)),
            VipRequest::Change { number, about, icon, tells, groups } => {
                let Some(vip) = self.all.get_mut(number) else { return };
                about.clone_into(&mut vip.about);
                groups.clone_into(&mut vip.groups);
                (vip.icon, vip.tells) = (*icon, *tells);
            }
            _ => return,
        }
        self.changes = self.changes.wrapping_add(1);
    }
}
