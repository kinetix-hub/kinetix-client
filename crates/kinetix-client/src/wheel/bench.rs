// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player does in the Gem Atelier and in the Fragment Workshop.

use std::time::{Duration, Instant};

use kinetix_protocol::{GemRequest, WheelRequest};

use super::dialogs::Question;
use super::reshape::{self, Drawn};
use super::told::Mod;
use super::words::Words;
use super::{Destiny, choice, put, taken, taken_text, workshop};
use crate::spell_list::open_spells;
use crate::stage::Stage;

/// How long each picture of the light in the workshop stays.
const FRAME: Duration = Duration::from_millis(150);

impl Destiny {
    /// What the buttons of the atelier and of the workshop do.
    pub(super) fn work(&mut self, act: &str, stage: &mut Stage) -> Option<WheelRequest> {
        let view = self.view.as_mut().filter(|view| view.is_own)?;
        let means = self.means;
        let number = |prefix: &str| act.strip_prefix(prefix)?.parse::<usize>().ok();
        let request = if act == "place" {
            self.atelier.place(view, &means);
            self.is_stale = true;
            return None;
        } else if act == "improve" {
            self.workshop.improve(view, &means)
        } else if let Some(place) = number("reshape-") {
            let (gem, place) = self.atelier.reshape(place, view, &means)?;
            self.drawn = Some(Drawn { gem, place });
            Some(GemRequest::Reshape { gem, place })
        } else if let Some(quality) = number("reveal-") {
            self.atelier.reveal_one(quality, view, &means)
        } else {
            let gem = self.atelier.to_dismantle(view, &means)?;
            self.ask(Question::Dismantle(gem), stage);
            None
        };
        request.map(WheelRequest::Gem)
    }

    /// Follows what is chosen in the two other pages.
    pub(super) fn follow_pages(&mut self, stage: &mut Stage) -> Option<WheelRequest> {
        let view = self.view.as_ref().filter(|view| view.is_own)?;
        let page = stage.text(&choice("page"));
        if let Some(of) = taken(stage, "to-mod").and_then(Mod::of_code) {
            self.workshop.find(of);
            stage.change(&choice("page"), "workshop".into());
            self.is_stale = true;
        }
        if page != self.page {
            (self.page, self.is_stale) = (page, true);
        }
        self.is_stale |= self.atelier.follow(view, stage);
        self.is_stale |= self.workshop.follow(stage);
        let gem = taken(stage, "lock").and_then(|gem| u16::try_from(gem).ok())?;
        self.atelier.lock(gem, view, &self.means).map(WheelRequest::Gem)
    }

    /// Opens the window with the two mods, and tells the server when the new one stays. Without that, the old one does.
    pub(super) fn choose_mod(&mut self, stage: &mut Stage) -> Option<WheelRequest> {
        if let (Some(mods), Some(drawn), Some(view)) = (self.drew.take(), self.drawn, &self.view) {
            let spells = self.spells.get_or_insert_with(|| open_spells(stage.root())).clone();
            let words = Words {
                vocation: view.wheel.vocation,
                points: &view.plan.points,
                effects: &[],
                interface: &stage.interface,
                spells: &spells,
            };
            match drawn.told(mods, &words, view) {
                Some(told) => Drawn::open(told, stage),
                None => self.drawn = None,
            }
        }
        let answer = taken_text(stage, "reshaped")?;
        stage.close(reshape::WINDOW);
        let Drawn { gem, place } = self.drawn.take().filter(|_| answer == "new")?;
        Some(WheelRequest::Gem(GemRequest::Accept { gem, place }))
    }

    /// The light goes on only while the workshop is seen.
    pub(super) fn light(&mut self, now: Instant, stage: &mut Stage) {
        if self.page != "workshop" || self.view.is_none() {
            self.next_frame = None;
            return;
        }
        if self.next_frame.is_none_or(|next| next <= now) {
            self.frame = (self.frame + 1) % workshop::FRAMES;
            self.next_frame = Some(now + FRAME);
            put(stage, "frame", self.frame.into());
        }
    }
}
