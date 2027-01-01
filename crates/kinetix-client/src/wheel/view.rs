// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The wheel that is seen, with what the player changed in it and the server does not know yet.

use kinetix_protocol::{VESSELS, Wheel, WheelAccess};

use super::board;
use super::mods::{self, Effect, QUALITIES};
use super::perks::VESSEL;
use super::presets::Plan;
use super::shown::{Place, Rights};

#[derive(Debug)]
pub struct View {
    pub is_own: bool,
    /// Of whose it is.
    pub name: String,
    /// As the server told it.
    pub wheel: Wheel,
    pub plan: Plan,
    pub chosen: Option<Place>,
}

/// A wheel without points, for who still cannot have one.
pub fn empty(vocation: u8) -> Wheel {
    let Plan { points, vessels } = Plan::default();
    Wheel {
        access: WheelAccess::Look,
        vocation,
        level_points: 0,
        extra_points: 0,
        slices: points,
        scrolls: Vec::new(),
        has_shrines: false,
        bought: 0,
        vessels,
        gems: Vec::new(),
        basic_grades: Vec::new(),
        supreme_grades: Vec::new(),
    }
}

/// Every point that the character has.
pub fn total(wheel: &Wheel) -> u32 {
    u32::from(wheel.level_points) + u32::from(wheel.extra_points) + mods::best_grades(wheel)
}

impl View {
    pub fn new(is_own: bool, name: String, wheel: Wheel) -> Self {
        let plan = Plan::of(&wheel);
        Self { is_own, name, wheel, plan, chosen: None }
    }

    /// The server told it again. What was being changed stays when it was not about that.
    pub fn tell(&mut self, wheel: Wheel) {
        let was_changed = self.is_dirty() && Plan::of(&wheel).points == self.wheel.slices;
        self.wheel = wheel;
        if was_changed {
            let is_there = |id: &u16| mods::own_gem(&self.wheel, *id).is_some();
            self.plan.vessels = self.plan.vessels.map(|gem| gem.filter(is_there));
        } else {
            self.plan = Plan::of(&self.wheel);
        }
    }

    pub fn total(&self) -> u32 {
        total(&self.wheel)
    }

    pub fn left(&self) -> u32 {
        self.total().saturating_sub(board::sum(&self.plan.points))
    }

    pub fn is_preview(&self) -> bool {
        self.is_own && self.total() == 0
    }

    pub fn is_dirty(&self) -> bool {
        self.plan != Plan::of(&self.wheel)
    }

    pub fn rights(&self, has_premium: bool) -> Rights {
        let access = if self.is_own { self.wheel.access } else { WheelAccess::Look };
        Rights {
            is_own: self.is_own,
            can_add: access != WheelAccess::Look,
            can_take: access == WheelAccess::Change,
            has_premium,
            left: self.left(),
        }
    }

    pub fn open_vessels(&self) -> u8 {
        board::count(&self.plan.points, self.wheel.vocation, VESSEL)
    }

    pub fn effects(&self) -> Vec<Effect> {
        mods::in_vessels(&self.wheel, &self.plan.vessels, self.open_vessels())
    }

    /// A vessel is open and nothing is in it.
    pub fn has_empty_vessel(&self) -> bool {
        let open = self.plan.vessels.iter().take(usize::from(self.open_vessels()).min(VESSELS));
        let fits = |(gem, quality): (&Option<u16>, u8)| {
            gem.and_then(|id| mods::own_gem(&self.wheel, id)).is_some_and(|gem| gem.quality == quality)
        };
        !open.zip(QUALITIES).all(fits)
    }

    pub fn add(&mut self, slice: usize, step: u32) {
        if self.rights(true).can_add {
            let left = self.left();
            board::add(&mut self.plan.points, slice, step, left);
        }
    }

    pub fn take(&mut self, slice: usize, step: u32) {
        if self.rights(true).can_take {
            board::take(&mut self.plan.points, slice, step);
        }
    }

    /// What the other button of the mouse does with a slice: it is filled, or emptied when nothing else fits.
    pub fn turn(&mut self, slice: usize, step: u32) {
        let before = self.plan;
        self.add(slice, if step > 1 { step } else { u32::MAX });
        if step <= 1 && self.plan == before {
            self.take(slice, u32::MAX);
        }
    }

    pub fn empty(&mut self) {
        if self.rights(true).can_take {
            self.plan.points = Plan::default().points;
        }
    }
}
