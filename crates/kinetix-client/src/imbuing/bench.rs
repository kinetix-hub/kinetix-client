// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What lies on the shrine and what the player chose about it. The server only knows of it when something is done.

use kinetix_protocol::{Imbued, Imbuement, ImbuingRequest, OnShrine, Shrine};

use super::Means;
use super::question::Question;

/// How the official client sorts them: by what they do, in this place for each three of their numbers.
const RANKS: [u8; 24] = [11, 12, 13, 14, 15, 1, 2, 3, 21, 16, 17, 18, 19, 20, 23, 5, 4, 6, 7, 10, 8, 24, 22, 9];
const LAST_RANK: u8 = 25;
/// Basic, intricate and powerful.
const MOST_STRENGTH: u8 = 2;

pub struct Bench {
    pub shrine: Shrine,
    pub place: usize,
    pub strength: u8,
    pub number: Option<u32>,
}

fn rank(imbuement: &Imbuement) -> u8 {
    let group = imbuement.number.checked_sub(1).map(|number| number as usize / 3);
    group.and_then(|group| RANKS.get(group)).copied().unwrap_or(LAST_RANK)
}

impl Bench {
    /// What was chosen before stays as far as it still can be.
    pub fn new(shrine: Shrine, before: Option<Self>, has_premium: bool) -> Self {
        let (place, strength, number) = before.map_or((0, 0, None), |old| (old.place, old.strength, old.number));
        let mut bench = Self { shrine, place, strength, number };
        match &bench.shrine.lies {
            OnShrine::Nothing => (bench.place, bench.strength, bench.number) = (0, 0, None),
            OnShrine::Thing { places, .. } => {
                let place = if place < places.len() { place } else { 0 };
                bench.select_place(place, has_premium);
            }
            OnShrine::Scroll { .. } => {
                bench.place = 0;
                bench.strength = strength.max(1);
                bench.choose_first();
            }
        }
        bench
    }

    pub fn is_scroll(&self) -> bool {
        matches!(self.shrine.lies, OnShrine::Scroll { .. })
    }

    /// The one that is in the chosen place.
    pub fn imbued(&self) -> Option<&Imbued> {
        let OnShrine::Thing { places, .. } = &self.shrine.lies else { return None };
        places.get(self.place)?.as_ref()
    }

    /// What is seen in the list.
    pub fn listed(&self) -> Vec<&Imbuement> {
        if let Some(imbued) = self.imbued() {
            return vec![&imbued.imbuement];
        }
        if self.shrine.lies == OnShrine::Nothing {
            return Vec::new();
        }
        let mut listed: Vec<_> = self.shrine.offers.iter().filter(|offer| offer.strength == self.strength).collect();
        listed.sort_by_key(|imbuement| rank(imbuement));
        listed
    }

    pub fn chosen(&self) -> Option<&Imbuement> {
        let number = self.number?;
        self.listed().into_iter().find(|imbuement| imbuement.number == number)
    }

    /// Scrolls always have one that is chosen.
    fn choose_first(&mut self) {
        if self.chosen().is_none() {
            self.number = self.listed().first().map(|imbuement| imbuement.number);
        }
    }

    pub fn select_place(&mut self, place: usize, has_premium: bool) {
        let OnShrine::Thing { places, .. } = &self.shrine.lies else { return };
        if place >= places.len() {
            return;
        }
        self.place = place;
        let imbued = self.imbued().map(|imbued| (imbued.imbuement.strength, imbued.imbuement.number));
        if let Some((strength, number)) = imbued {
            (self.strength, self.number) = (strength, Some(number));
        } else {
            self.number = None;
            if !has_premium {
                self.strength = 0;
            }
        }
    }

    pub fn select_strength(&mut self, strength: u8, has_premium: bool) {
        let fewest = u8::from(self.is_scroll());
        let can_be = (fewest..=MOST_STRENGTH).contains(&strength) && (strength == 0 || has_premium);
        if !can_be || strength == self.strength || self.imbued().is_some() {
            return;
        }
        (self.strength, self.number) = (strength, None);
        if self.is_scroll() {
            self.choose_first();
        }
    }

    pub fn select(&mut self, number: u32) {
        if self.listed().iter().any(|imbuement| imbuement.number == number) {
            self.number = Some(number);
        }
    }

    /// How many of an ingredient the character has.
    pub fn owned(&self, id: u16) -> u16 {
        self.shrine.owned.iter().find(|(own, _)| *own == id).map_or(0, |(_, amount)| *amount)
    }

    /// Whether everything that it takes is there.
    pub fn can_imbue(&self, imbuement: &Imbuement, means: &Means) -> bool {
        let has_all = imbuement.ingredients.iter().all(|part| self.owned(part.id) >= part.amount);
        has_all && means.gold >= imbuement.price.into() && (imbuement.strength == 0 || means.has_premium)
    }

    /// What the button does, and what is asked before.
    pub fn asks(&self, means: &Means) -> Option<(Question, ImbuingRequest)> {
        let place = u8::try_from(self.place).ok()?;
        if let Some(imbued) = self.imbued() {
            let (name, price) = (imbued.imbuement.name.clone(), imbued.removal);
            let can_be_done = means.gold >= price.into();
            return can_be_done.then_some((Question::Clear { name, price }, ImbuingRequest::Clear(place)));
        }
        let chosen = self.chosen().filter(|chosen| self.can_imbue(chosen, means))?;
        let question = Question::Imbue { name: chosen.name.clone(), price: chosen.price };
        Some((question, ImbuingRequest::Imbue { place, number: chosen.number }))
    }
}
