// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Draws what is seen for a moment: effects on the tiles and what flies over them.

use kinetix_assets::{Appearances, Look};
use kinetix_core::Position;

use super::figure::Figure;
use super::{Land, MapView, TILE};
use crate::effects::{Missile, Passing};

/// The picture of an effect goes with the tile, as the one of an item.
pub fn effect<'a>(files: &'a Appearances, passing: &Passing, at: Position) -> Option<Figure<'a>> {
    let look = Look { x: at.x.into(), y: at.y.into(), z: at.z.into(), ..Look::default() };
    Some(Figure::new(files.effect(passing.effect)?, look))
}

pub fn missile<'a>(files: &'a Appearances, missile: &Missile) -> Option<Figure<'a>> {
    let look = Look { x: missile.side.0.into(), y: missile.side.1.into(), ..Look::default() };
    Some(Figure::new(files.missile(missile.missile)?, look))
}

impl MapView {
    // ASSUMED(15.40): over the creatures and below what is on top of everything, as in the OTClient.
    pub(super) fn effects(&mut self, effects: &[Passing], at: Position, place: (f32, f32), elevation: i32) {
        let files = self.appearances.clone();
        for passing in effects {
            let (Some(figure), Some(age)) = (effect(&files, passing, at), passing.age) else { continue };
            let mut phase = 0;
            if let Some((now, left)) = files.phase(figure.thing, age) {
                self.next_change = self.next_change.min(left);
                phase = now;
            }
            self.passing(figure, phase, place, elevation, passing.opacity);
        }
    }

    // ASSUMED(15.40): over everything of its floor, as in the OTClient.
    pub(super) fn missiles(&mut self, land: &dyn Land, z: u8, corner: (i32, i32), now: u64) {
        let files = self.appearances.clone();
        for flying in land.missiles().iter().filter(|missile| missile.floor == z) {
            let Some(figure) = missile(&files, flying) else { continue };
            let phase = files.phase(figure.thing, now).map_or(0, |(phase, _)| phase);
            let place = (flying.at.0 - corner.0 as f32, flying.at.1 - corner.1 as f32);
            self.passing(figure, phase, place, 0, flying.opacity);
        }
    }

    /// Until a picture is ready the one before it stays. Without any, it is seen a little later: it is not a flicker,
    /// because it was not there before.
    fn passing(&mut self, figure: Figure<'_>, phase: u32, place: (f32, f32), elevation: i32, opacity: f32) {
        let files = self.appearances.clone();
        let mut is_ready = |id: u32| self.world.sprites.place(id).is_some();
        let ready = (0..=phase).rev().find(|&phase| figure.sprites(&files, phase).all(&mut is_ready));
        if ready != Some(phase) {
            self.wanted.extend(figure.sprites(&files, phase));
        }
        if let Some(phase) = ready {
            self.world.opacity = opacity;
            self.figure(figure, phase, place, elevation);
            self.world.opacity = 1.0;
        }
    }

    /// Asks for every picture of what flies, before it is seen.
    pub(super) fn want_missiles(&mut self, land: &dyn Land) {
        let files = self.appearances.clone();
        for figure in land.missiles().iter().filter_map(|flying| missile(&files, flying)) {
            self.want_phases(figure);
        }
    }

    pub(super) fn want_phases(&mut self, figure: Figure<'_>) {
        for phase in 0..u32::from(figure.thing.phases) {
            let mut ready = |id| self.world.sprites.place(id).is_some() || self.broken.contains(&id);
            self.wanted.extend(figure.sprites(&self.appearances, phase).filter(|&id| !ready(id)));
        }
    }
}

/// Where the light of something that flies comes from, in pixels from a corner of the world.
pub fn lamp(missile: &Missile, corner: (i32, i32)) -> (f32, f32) {
    (missile.at.0 - (corner.0 * TILE) as f32, missile.at.1 - (corner.1 * TILE) as f32)
}
