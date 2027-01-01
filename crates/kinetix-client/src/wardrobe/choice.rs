// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is chosen in the window of the outfits, and the rules of what goes together. They are the ones of the official
//! window.

use kinetix_assets::Appearances;
use kinetix_core::{Direction, OUTFIT_COLORS, Position};
use kinetix_protocol::{Dressed, Garment, Order, Outfit, Source, Wardrobe, WardrobeRequest};

use super::presets::Preset;

/// Each thing that is turned on and off, in the order of `CHECKS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Movement,
    Outfit,
    Familiar,
    Floor,
    FirstAddon,
    SecondAddon,
    Mount,
    AnyMount,
    Podium,
}

pub const CHECKS: [(Check, &str); 9] = [
    (Check::Movement, "movement"),
    (Check::Outfit, "outfit"),
    (Check::Familiar, "familiar"),
    (Check::Floor, "floor"),
    (Check::FirstAddon, "first-addon"),
    (Check::SecondAddon, "second-addon"),
    (Check::Mount, "mount"),
    (Check::AnyMount, "any-mount"),
    (Check::Podium, "podium"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Checked {
    pub is_on: bool,
    pub is_off_limits: bool,
}

/// What the window is open for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Own,
    TriedOutfit,
    TriedMount,
    Hireling(u32),
    TriedHireling,
    Podium {
        at: Position,
        id: u16,
        stack: u8,
    },
    /// Only looks at what there is, from the Cyclopedia.
    Seen,
}

/// What the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Outfits,
    Mounts,
    Familiars,
    Presets,
}

pub const KINDS: [(Kind, &str); 4] =
    [(Kind::Outfits, "outfits"), (Kind::Mounts, "mounts"), (Kind::Familiars, "familiars"), (Kind::Presets, "presets")];

/// Something that may be chosen, and what the files tell of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub garment: Garment,
    /// The one of the other sex.
    other: Option<u16>,
    is_male: Option<bool>,
    pub is_painted: bool,
}

/// What the window keeps for the next time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Habits {
    pub walks: bool,
    pub shows_familiar: bool,
    pub shows_floor: bool,
}

// ASSUMED(15.40): what is on the first time. The official client has it in its program.
impl Default for Habits {
    fn default() -> Self {
        Self { walks: false, shows_familiar: true, shows_floor: true }
    }
}

pub struct Choice {
    pub purpose: Purpose,
    pub outfits: Vec<Piece>,
    pub mounts: Vec<Piece>,
    pub familiars: Vec<Piece>,
    pub outfit: Option<usize>,
    pub mount: Option<usize>,
    pub familiar: Option<usize>,
    /// The one of the other sex of each pair.
    is_other: bool,
    pub colors: [u8; 4],
    pub mount_colors: [u8; 4],
    /// The addons that are worn when the outfit has them.
    wanted_addons: u8,
    checks: [Checked; CHECKS.len()],
    pub direction: Direction,
}

/// The way that each turn goes.
const TURNS: [Direction; 4] = [Direction::South, Direction::East, Direction::North, Direction::West];

fn rank(source: Source) -> u8 {
    match source {
        Source::Owned => 0,
        Source::Golden => 1,
        Source::Tokens => 2,
        Source::Store(_) => 3,
    }
}

/// The client knows no others.
pub fn known(colors: [u8; 4]) -> [u8; 4] {
    colors.map(|color| if usize::from(color) < OUTFIT_COLORS { color } else { 0 })
}

/// Who is owned first, and then by number, as in the official list.
fn pieces(garments: &[Garment], pairs: &[(u16, u16)], files: &Appearances) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = garments
        .iter()
        .map(|garment| {
            let pair = pairs.iter().find(|(man, woman)| [*man, *woman].contains(&garment.look));
            let file = files.outfit(garment.look);
            // The files may have fewer addons than the server tells.
            let addons =
                file.map_or(garment.addons, |file| garment.addons & ((1 << (file.height.clamp(1, 3) - 1)) - 1));
            Piece {
                garment: Garment { addons, ..garment.clone() },
                other: pair.map(|(man, woman)| if *man == garment.look { *woman } else { *man }),
                is_male: pair.map(|(man, _)| *man == garment.look),
                is_painted: file.is_some_and(|file| file.layers > 1),
            }
        })
        .collect();
    pieces.sort_by_key(|piece| (rank(piece.garment.source), piece.garment.look));
    pieces
}

fn find(pieces: &[Piece], look: u16) -> Option<usize> {
    pieces.iter().position(|piece| piece.garment.look == look || piece.other == Some(look))
}

impl Piece {
    pub fn look(&self, is_other: bool) -> u16 {
        self.other.filter(|_| is_other).unwrap_or(self.garment.look)
    }

    pub fn is_owned(&self) -> bool {
        self.garment.source == Source::Owned
    }
}

impl Choice {
    pub fn new(wardrobe: &Wardrobe, files: &Appearances, habits: Habits, looks: Direction) -> Self {
        let no_pairs = Vec::new();
        let (purpose, pairs) = match &wardrobe.dressed {
            Dressed::Own { .. } => (Purpose::Own, &no_pairs),
            Dressed::TriedOutfit => (Purpose::TriedOutfit, &no_pairs),
            Dressed::TriedMount => (Purpose::TriedMount, &no_pairs),
            Dressed::Hireling(creature) => (Purpose::Hireling(*creature), &no_pairs),
            Dressed::TriedHireling(pairs) => (Purpose::TriedHireling, pairs),
            Dressed::Podium { pairs, at, id, stack, .. } => {
                (Purpose::Podium { at: *at, id: *id, stack: *stack }, pairs)
            }
        };
        let (shows_outfit, shows_podium) = match wardrobe.dressed {
            Dressed::Podium { shows_podium, shows_outfit, .. } => (shows_outfit, shows_podium),
            _ => (true, false),
        };
        let direction = if let Dressed::Podium { direction, .. } = wardrobe.dressed { direction } else { looks };
        let mut choice = Self {
            purpose,
            outfits: pieces(&wardrobe.outfits, pairs, files),
            mounts: pieces(&wardrobe.mounts, &[], files),
            familiars: pieces(&wardrobe.familiars, &[], files),
            outfit: None,
            mount: None,
            familiar: None,
            is_other: false,
            colors: known(wardrobe.outfit.colors),
            mount_colors: known(wardrobe.outfit.mount_colors),
            wanted_addons: wardrobe.outfit.addons,
            checks: [Checked::default(); CHECKS.len()],
            direction,
        };
        let stands = matches!(purpose, Purpose::Podium { .. } | Purpose::Hireling(_) | Purpose::TriedHireling);
        choice.set(Check::Movement, habits.walks && !stands);
        choice.set(Check::Floor, habits.shows_floor);
        choice.set(Check::Familiar, habits.shows_familiar);
        choice.set(Check::Outfit, shows_outfit);
        choice.set(Check::Podium, shows_podium);
        choice.set(Check::Mount, wardrobe.rides || purpose == Purpose::TriedMount);
        choice.set(Check::AnyMount, matches!(wardrobe.dressed, Dressed::Own { any_mount: true }));
        // Who has no mount yet begins with the first one.
        choice.mount = (!choice.mounts.is_empty()).then_some(0);
        choice.take(wardrobe.outfit, wardrobe.familiar);
        choice.settle();
        choice
    }

    pub fn is_on(&self, check: Check) -> bool {
        self.checks.get(check as usize).is_some_and(|checked| checked.is_on)
    }

    pub fn checked(&self, check: Check) -> Checked {
        self.checks.get(check as usize).copied().unwrap_or_default()
    }

    fn set(&mut self, check: Check, is_on: bool) {
        if let Some(checked) = self.checks.get_mut(check as usize) {
            checked.is_on = is_on;
        }
    }

    fn limit(&mut self, check: Check, is_off_limits: bool) {
        if let Some(checked) = self.checks.get_mut(check as usize) {
            checked.is_off_limits = is_off_limits;
        }
    }

    /// The player turned something on or off.
    pub fn check(&mut self, check: Check, is_on: bool) {
        if self.checked(check).is_off_limits {
            return;
        }
        self.set(check, is_on);
        for (addon, bit) in [(Check::FirstAddon, 1), (Check::SecondAddon, 2)] {
            if addon == check {
                self.wanted_addons = if is_on { self.wanted_addons | bit } else { self.wanted_addons & !bit };
            }
        }
        self.settle();
    }

    /// Makes what is on go together again.
    fn settle(&mut self) {
        match self.purpose {
            Purpose::Own | Purpose::Seen => {
                if !self.is_on(Check::Outfit) && !self.is_on(Check::Mount) {
                    self.set(Check::Outfit, true);
                }
                let is_alone = self.is_on(Check::Outfit) && !self.is_on(Check::Mount);
                self.limit(Check::Outfit, is_alone);
            }
            Purpose::Podium { .. } => {
                let is_empty = !self.is_on(Check::Outfit) && !self.is_on(Check::Mount);
                if is_empty {
                    self.set(Check::Podium, true);
                }
                self.limit(Check::Podium, is_empty);
            }
            Purpose::TriedOutfit => {
                self.set(Check::Outfit, true);
                self.limit(Check::Outfit, true);
            }
            Purpose::TriedMount => self.limit(Check::Mount, true),
            Purpose::Hireling(_) | Purpose::TriedHireling => {}
        }
        for (check, is_empty) in [(Check::Mount, self.mounts.is_empty()), (Check::Familiar, self.familiars.is_empty())]
        {
            if is_empty {
                self.set(check, false);
                self.limit(check, true);
            }
        }
        let has =
            if self.is_on(Check::Outfit) { self.chosen(Kind::Outfits).map_or(0, |one| one.garment.addons) } else { 0 };
        for (addon, bit) in [(Check::FirstAddon, 1), (Check::SecondAddon, 2)] {
            self.limit(addon, has & bit == 0);
            self.set(addon, has & self.wanted_addons & bit != 0);
        }
    }

    pub fn pieces(&self, kind: Kind) -> &[Piece] {
        match kind {
            Kind::Outfits => &self.outfits,
            Kind::Mounts => &self.mounts,
            Kind::Familiars => &self.familiars,
            Kind::Presets => &[],
        }
    }

    pub fn place(&self, kind: Kind) -> Option<usize> {
        match kind {
            Kind::Outfits => self.outfit,
            Kind::Mounts => self.mount,
            Kind::Familiars => self.familiar,
            Kind::Presets => None,
        }
    }

    pub fn chosen(&self, kind: Kind) -> Option<&Piece> {
        self.pieces(kind).get(self.place(kind)?)
    }

    pub fn choose(&mut self, kind: Kind, place: usize) {
        let place = Some(place).filter(|place| *place < self.pieces(kind).len());
        match kind {
            Kind::Outfits => self.outfit = place,
            Kind::Mounts => self.mount = place,
            Kind::Familiars => self.familiar = place,
            Kind::Presets => {}
        }
        self.settle();
    }

    /// A list that is seen always has something chosen.
    pub fn look_at(&mut self, kind: Kind) {
        if self.place(kind).is_none() {
            self.choose(kind, 0);
        }
    }

    /// Everything of somebody at once.
    fn take(&mut self, outfit: Outfit, familiar: u16) {
        if outfit.look != 0 {
            let found = find(&self.outfits, outfit.look);
            self.outfit = found.or((!self.outfits.is_empty()).then_some(0));
            self.is_other = self.chosen(Kind::Outfits).is_some_and(|one| one.other == Some(outfit.look));
            (self.colors, self.wanted_addons) = (known(outfit.colors), outfit.addons);
        }
        if outfit.mount != 0 {
            self.mount = find(&self.mounts, outfit.mount).or((!self.mounts.is_empty()).then_some(0));
        }
        self.mount_colors = known(outfit.mount_colors);
        if familiar != 0 {
            self.familiar = find(&self.familiars, familiar).or((!self.familiars.is_empty()).then_some(0));
        }
    }

    /// The one that was kept, as far as the player has it.
    pub fn wear(&mut self, preset: &Preset) {
        self.take(preset.outfit, preset.familiar);
        if preset.outfit.mount == 0 {
            self.set(Check::Mount, false);
        }
        if matches!(self.purpose, Purpose::Podium { .. }) {
            self.set(Check::Outfit, preset.outfit.look != 0);
        }
        self.settle();
    }

    /// Everything that is chosen, also what is not seen.
    pub fn kept(&self, name: &str) -> Preset {
        let keeps_outfit = !matches!(self.purpose, Purpose::Podium { .. }) || self.is_on(Check::Outfit);
        let worn = self.worn();
        let outfit = if keeps_outfit { self.look() } else { 0 };
        Preset {
            name: name.to_owned(),
            outfit: Outfit {
                look: outfit,
                colors: if keeps_outfit { self.colors } else { [0; 4] },
                addons: if keeps_outfit { worn.addons } else { 0 },
                mount: self.look_of(Kind::Mounts),
                mount_colors: self.mount_colors,
                item: 0,
            },
            familiar: self.look_of(Kind::Familiars),
        }
    }

    fn look(&self) -> u16 {
        self.chosen(Kind::Outfits).map_or(0, |one| one.look(self.is_other))
    }

    fn look_of(&self, kind: Kind) -> u16 {
        self.chosen(kind).map_or(0, |one| one.garment.look)
    }

    /// What is seen of it now.
    pub fn worn(&self) -> Outfit {
        let addon = |check, bit| if self.is_on(check) { bit } else { 0 };
        Outfit {
            look: if self.is_on(Check::Outfit) { self.look() } else { 0 },
            colors: self.colors,
            addons: addon(Check::FirstAddon, 1) | addon(Check::SecondAddon, 2),
            mount: if self.is_on(Check::Mount) { self.look_of(Kind::Mounts) } else { 0 },
            mount_colors: self.mount_colors,
            item: 0,
        }
    }

    pub fn called(&self) -> u16 {
        if self.is_on(Check::Familiar) { self.look_of(Kind::Familiars) } else { 0 }
    }

    /// The colors that are changed while this list is seen, when what is chosen in it can be painted.
    pub fn painted(&mut self, kind: Kind) -> Option<&mut [u8; 4]> {
        self.chosen(kind).filter(|one| one.is_painted)?;
        match kind {
            Kind::Outfits => Some(&mut self.colors),
            Kind::Mounts => Some(&mut self.mount_colors),
            Kind::Familiars | Kind::Presets => None,
        }
    }

    /// Whether who is dressed is a man, when its outfit has one for each.
    pub fn is_male(&self) -> Option<bool> {
        self.chosen(Kind::Outfits)?.is_male.map(|is_male| is_male != self.is_other)
    }

    pub fn is_other(&self) -> bool {
        self.is_other
    }

    pub fn change_sex(&mut self, is_male: bool) {
        if self.is_male().is_some_and(|now| now != is_male) {
            self.is_other = !self.is_other;
        }
    }

    pub fn turn(&mut self, to_the_right: bool) {
        let now = TURNS.iter().position(|turn| *turn == self.direction).unwrap_or_default();
        let next = (now + if to_the_right { 1 } else { TURNS.len() - 1 }) % TURNS.len();
        self.direction = TURNS.get(next).copied().unwrap_or_default();
    }

    pub fn can_be_confirmed(&self) -> bool {
        let Some(outfit) = self.chosen(Kind::Outfits) else { return false };
        let is_podium = matches!(self.purpose, Purpose::Podium { .. });
        let has_outfit = outfit.is_owned() || (is_podium && !self.is_on(Check::Outfit));
        let has_mount = !self.is_on(Check::Mount) || self.chosen(Kind::Mounts).is_none_or(Piece::is_owned);
        has_outfit && has_mount
    }

    /// Asks the server for it. `None` when the window only shows things, or when it cannot be.
    pub fn order(&self) -> Option<Order> {
        if !self.can_be_confirmed() {
            return None;
        }
        let Preset { mut outfit, familiar, .. } = self.kept("");
        if !self.chosen(Kind::Mounts).is_some_and(Piece::is_owned) {
            outfit.mount = 0;
        }
        let rides = self.is_on(Check::Mount);
        Some(Order::Wardrobe(match self.purpose {
            Purpose::Own => WardrobeRequest::Wear { outfit, rides, familiar, any_mount: self.is_on(Check::AnyMount) },
            Purpose::Hireling(creature) => WardrobeRequest::DressHireling { outfit, creature },
            Purpose::Podium { at, id, stack } => {
                // ASSUMED(15.40): this message does not tell whether the mount is shown, so without it there is none.
                outfit.mount = if rides { outfit.mount } else { 0 };
                let shows_podium = self.is_on(Check::Podium);
                WardrobeRequest::Show { outfit, at, id, stack, direction: self.direction, shows_podium }
            }
            Purpose::TriedOutfit | Purpose::TriedMount | Purpose::TriedHireling | Purpose::Seen => return None,
        }))
    }
}
