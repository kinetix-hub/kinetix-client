// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The wheels that the player keeps with a name. A gem is known by its mods, because its number is another one after
//! some other gem is gone.

use kinetix_protocol::{SLICES, VESSELS, Wheel};
use toml::{Table, Value as Kept};

use super::board::{self, Points};
use super::code::Mods;
use super::mods::{QUALITIES, own_gem};

pub const MOST: usize = 10;
pub const MOST_LETTERS: usize = 32;
/// The name of the first one. Not translated, as in the official client.
const FIRST_NAME: &str = "Default-Preset";

/// What can be changed in a wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub points: Points,
    pub vessels: [Option<u16>; VESSELS],
}

impl Default for Plan {
    fn default() -> Self {
        Self { points: [0; SLICES], vessels: [None; VESSELS] }
    }
}

impl Plan {
    pub fn of(wheel: &Wheel) -> Self {
        Self { points: wheel.slices, vessels: wheel.vessels }
    }

    /// The mods of the gem in each vessel.
    pub fn mods(&self, wheel: &Wheel) -> [Mods; VESSELS] {
        self.vessels
            .map(|gem| gem.and_then(|id| own_gem(wheel, id)).map(|gem| gem.mods().collect()).unwrap_or_default())
    }

    /// Finds gems with these mods: the ones that are in the vessels now are taken first.
    pub fn found(points: Points, mods: &[Mods; VESSELS], wheel: &Wheel) -> Self {
        let mut vessels = [None; VESSELS];
        for only_own in [true, false] {
            for (place, (mods, quality)) in mods.iter().zip(QUALITIES).enumerate() {
                let fits = |id: u16| {
                    own_gem(wheel, id).is_some_and(|gem| gem.quality == quality && gem.mods().eq(mods.iter().copied()))
                };
                let is_free = |id: &u16| !vessels.contains(&Some(*id)) && fits(*id);
                let own = wheel.vessels.get(place).copied().flatten().filter(is_free);
                let found = if only_own { own } else { wheel.gems.iter().map(|gem| gem.id).find(is_free) };
                if let Some(vessel) = vessels.get_mut(place)
                    && vessel.is_none()
                {
                    *vessel = found;
                }
            }
        }
        Self { points, vessels }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    pub name: String,
    pub plan: Plan,
}

/// As it is in the file, before the gems are known.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Written {
    name: String,
    vocation: u8,
    points: Points,
    mods: [Mods; VESSELS],
}

#[derive(Debug, Default)]
pub struct Presets {
    written: Vec<Written>,
    pub all: Vec<Preset>,
    /// The one that is seen.
    pub current: usize,
    has_told: bool,
}

/// Blank names and those of another preset are refused.
pub fn is_good_name(all: &[Preset], name: &str) -> bool {
    !name.trim().is_empty() && all.iter().all(|preset| preset.name != name.trim())
}

pub fn clean(name: &str) -> String {
    name.trim().chars().take(MOST_LETTERS).collect()
}

fn read_one(kept: &Kept) -> Option<Written> {
    let number = |value: &Kept| value.as_integer().and_then(|number| u16::try_from(number).ok());
    let points: Vec<_> = kept.get("points")?.as_array()?.iter().map_while(number).collect();
    let mut mods: [Mods; VESSELS] = Default::default();
    for (own, kept) in mods.iter_mut().zip(kept.get("gems").and_then(Kept::as_array).into_iter().flatten()) {
        let all = kept.as_array().into_iter().flatten().take(3);
        *own = all.map_while(number).filter_map(|number| u8::try_from(number).ok()).collect();
    }
    Some(Written {
        name: clean(kept.get("name")?.as_str()?),
        vocation: number(kept.get("vocation")?)? as u8,
        points: points.try_into().ok()?,
        mods,
    })
}

impl Presets {
    /// Anything may be in the file. What is not a preset is left out.
    pub fn read(kept: Option<&Kept>) -> Self {
        let all = kept.and_then(|kept| kept.get("all")).and_then(Kept::as_array);
        let written = all.into_iter().flatten().filter_map(read_one).take(MOST).collect();
        Self { written, ..Self::default() }
    }

    pub fn kept(&self, wheel: &Wheel) -> Kept {
        let numbers = |all: &mut dyn Iterator<Item = i64>| Kept::Array(all.map(Kept::Integer).collect());
        let one = |preset: &Preset| {
            let gems = preset.plan.mods(wheel).map(|mods| numbers(&mut mods.into_iter().map(i64::from)));
            Kept::Table(Table::from_iter([
                ("name".to_owned(), Kept::String(preset.name.clone())),
                ("vocation".to_owned(), Kept::Integer(wheel.vocation.into())),
                ("points".to_owned(), numbers(&mut preset.plan.points.iter().copied().map(i64::from))),
                ("gems".to_owned(), Kept::Array(gems.to_vec())),
            ]))
        };
        let all = self.all.iter().map(one).collect();
        Kept::Table(Table::from_iter([("all".to_owned(), Kept::Array(all))]))
    }

    /// Makes the presets fit the wheel that the server told. Returns whether one of them had to be another than it was,
    /// which is told once. With `is_settled`, what is seen is what the server has.
    pub fn follow(&mut self, wheel: &Wheel, most: u32, is_settled: bool) -> bool {
        let mut has_changed = false;
        for written in std::mem::take(&mut self.written) {
            if written.vocation != wheel.vocation || !is_good_name(&self.all, &written.name) {
                has_changed = true;
                continue;
            }
            let plan = Plan::found(written.points, &written.mods, wheel);
            has_changed |= plan.mods(wheel) != written.mods;
            self.all.push(Preset { name: written.name, plan });
        }
        let is_own = |id: &u16| own_gem(wheel, *id).is_some();
        for preset in &mut self.all {
            let before = preset.plan;
            board::fit(&mut preset.plan.points, most);
            preset.plan.vessels = preset.plan.vessels.map(|gem| gem.filter(is_own));
            has_changed |= preset.plan != before;
        }
        if is_settled || self.all.is_empty() {
            self.settle(&Plan::of(wheel));
        }
        has_changed && !std::mem::replace(&mut self.has_told, true)
    }

    /// The preset that is seen is the one that the server has. When none is the same, the one that was seen becomes it.
    pub fn settle(&mut self, worn: &Plan) {
        let is_same = |preset: &Preset| preset.plan == *worn;
        if self.all.get(self.current).is_some_and(is_same) {
            return;
        }
        if let Some(at) = self.all.iter().position(is_same) {
            self.current = at;
        } else if let Some(preset) = self.all.iter_mut().min_by_key(|preset| distance(&preset.plan, worn)) {
            let name = preset.name.clone();
            preset.plan = *worn;
            self.current = self.all.iter().position(|preset| preset.name == name).unwrap_or_default();
        } else {
            (self.all, self.current) = (vec![Preset { name: FIRST_NAME.to_owned(), plan: *worn }], 0);
        }
    }

    pub fn current(&self) -> Option<&Preset> {
        self.all.get(self.current)
    }

    pub fn keep(&mut self, plan: Plan) {
        if let Some(preset) = self.all.get_mut(self.current) {
            preset.plan = plan;
        }
    }

    pub fn add(&mut self, name: &str, plan: Plan) {
        if self.all.len() < MOST && is_good_name(&self.all, name) {
            self.all.push(Preset { name: clean(name), plan });
            self.current = self.all.len() - 1;
        }
    }

    pub fn rename(&mut self, name: &str) {
        if is_good_name(&self.all, name)
            && let Some(preset) = self.all.get_mut(self.current)
        {
            preset.name = clean(name);
        }
    }

    /// The last one stays.
    pub fn delete(&mut self) {
        if self.all.len() > 1 && self.current < self.all.len() {
            self.all.remove(self.current);
            self.current = self.current.min(self.all.len() - 1);
        }
    }
}

/// How much two wheels are different: the points that are elsewhere, and then the gems.
fn distance(one: &Plan, other: &Plan) -> (u32, usize) {
    let points = one.points.iter().zip(&other.points).map(|(one, other)| u32::from(one.abs_diff(*other))).sum();
    (points, one.vessels.iter().zip(&other.vessels).filter(|(one, other)| one != other).count())
}
