// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The magic of what is worn, kept in sight at the side with the time that it still lasts. The server only tells it
//! while it is followed.

use std::time::{Duration, Instant};

use kinetix_assets::Appearances;
use kinetix_protocol::{ImbuingRequest, Lasting, WornImbuements};
use kinetix_ui::{Interface, Value};
use toml::{Table, Value as Kind};

use super::put;
use crate::clock;
use crate::inspect;
use crate::inventory::{self, Left};
use crate::layouts::Layouts;
use crate::stage::Stage;

pub const WINDOW: &str = "imbuement-tracker";
pub const DATA: &str = "imbuement-tracker";
pub const LAYOUT: &str = "layout.imbuement-tracker";
const HOUR: u32 = 3600;
/// Less than the first is almost gone, and from the second on it is almost new.
const LIMITS: [u32; 2] = [HOUR, 3 * HOUR];
/// What can be left out of it.
const SHOWN: [&str; 4] = ["empty", "gone", "used", "lasting"];
/// The seconds are written when there is less than this.
const WITH_SECONDS: u32 = 600;

/// Which place of the body is at this part of the data.
pub fn place_of(path: &str, stage: &Stage) -> Option<u8> {
    let row = path.strip_prefix(DATA)?.strip_suffix(".item")?;
    stage.number(&format!("{DATA}{row}.slot")).map(|slot| slot as u8)
}

pub struct Tracker {
    worn: Vec<WornImbuements>,
    since: Option<Instant>,
    /// The server was asked to tell of them.
    follows: bool,
    // ASSUMED(15.40): everything is shown at first.
    shows: [bool; 4],
    greets: bool,
    is_stale: bool,
    left: Left,
    language: String,
    wake_at: Option<Instant>,
}

impl Default for Tracker {
    fn default() -> Self {
        Self {
            worn: Vec::new(),
            since: None,
            follows: false,
            shows: [true; 4],
            greets: false,
            is_stale: false,
            left: Left::default(),
            language: String::new(),
            wake_at: None,
        }
    }
}

/// Which of the four it is, by the time that is left.
fn state(place: Option<u32>) -> usize {
    match place {
        None | Some(0) => 0,
        Some(left) => 1 + LIMITS.iter().filter(|limit| left >= **limit).count(),
    }
}

fn name_of(state: usize) -> &'static str {
    SHOWN.get(state).copied().unwrap_or_default()
}

fn seconds_left(lasting: &Lasting, passed: u32) -> u32 {
    if lasting.runs { lasting.left.saturating_sub(passed) } else { lasting.left }
}

fn shown(place: Option<&Lasting>, passed: u32, interface: &Interface) -> Value {
    let Some(lasting) = place else {
        let hint = interface.translate("imbuement-tracker.no-imbuement", &[]);
        return Value::map([("state", name_of(0).into()), ("hint", hint.into())]);
    };
    let left = seconds_left(lasting, passed);
    let hint = [("name", lasting.name.as_str().into()), ("left", clock::left(left).into())];
    Value::map([
        ("state", name_of(state(Some(left)).max(1)).into()),
        ("picture", inspect::imbuement(lasting.icon)),
        ("left", clock::left_short(left).into()),
        ("hint", interface.translate("imbuement-tracker.hint", &hint).into()),
    ])
}

impl Tracker {
    pub fn hear(&mut self, worn: &[WornImbuements], now: Instant) {
        self.worn = worn.to_vec();
        (self.since, self.is_stale) = (Some(now), true);
    }

    pub fn open(&mut self, layouts: &Layouts) {
        let kept = layouts.read_own(WINDOW);
        let read = |name: &str| kept.as_ref().and_then(|kept| kept.get(name)?.as_bool());
        self.shows = SHOWN.map(|name| read(name).unwrap_or(true));
        (self.greets, self.is_stale) = (true, true);
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.wake_at
    }

    pub fn update(
        &mut self,
        now: Instant,
        files: &Appearances,
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> Option<ImbuingRequest> {
        if std::mem::take(&mut self.greets) {
            stage.change(LAYOUT, Value::map(SHOWN.into_iter().zip(self.shows.map(Value::from))));
        }
        let shows = SHOWN.map(|name| stage.value(&format!("{LAYOUT}.{name}")) != Value::Bool(false));
        if shows != self.shows {
            (self.shows, self.is_stale) = (shows, true);
            let kept = SHOWN.into_iter().zip(shows).map(|(name, shows)| (name.to_owned(), Kind::Boolean(shows)));
            layouts.keep_own(WINDOW, Some(Kind::Table(Table::from_iter(kept))));
        }
        let expiry = stage.choices.expiry;
        let left = Left::new(expiry.inventory, expiry.unused);
        let is_same = left == self.left && stage.interface.language() == self.language;
        if !is_same || self.wake_at.is_some_and(|at| at <= now) {
            (self.left, self.is_stale) = (left, true);
            stage.interface.language().clone_into(&mut self.language);
        }
        let is_open = stage.interface.is_open(WINDOW);
        if !is_open {
            (self.is_stale, self.wake_at) = (true, None);
        } else if std::mem::take(&mut self.is_stale) {
            self.show(now, files, stage);
        }
        (std::mem::replace(&mut self.follows, is_open) != is_open).then_some(ImbuingRequest::Follow(is_open))
    }

    fn show(&mut self, now: Instant, files: &Appearances, stage: &mut Stage) {
        let since = self.since.unwrap_or(now);
        let passed = u32::try_from(now.saturating_duration_since(since).as_secs()).unwrap_or(u32::MAX);
        let left = |place: &Option<Lasting>| place.as_ref().map(|lasting| seconds_left(lasting, passed));
        let is_wanted = |worn: &&WornImbuements| {
            worn.places.iter().any(|place| self.shows.get(state(left(place))).copied().unwrap_or_default())
        };
        let row = |worn: &WornImbuements| {
            let places = worn.places.iter().map(|place| shown(place.as_ref(), passed, &stage.interface));
            Value::map([
                ("slot", u32::from(worn.slot).into()),
                ("item", inventory::described(&(worn.item.clone(), since), files, now, self.left)),
                ("places", Value::List(places.collect())),
            ])
        };
        let rows = Value::List(self.worn.iter().filter(is_wanted).map(row).collect());
        // When the first of them is written in another way.
        let running = self.worn.iter().flat_map(|worn| &worn.places).flatten().filter(|lasting| lasting.runs);
        let changes = running.map(|lasting| seconds_left(lasting, passed)).filter(|left| *left > 0);
        let next = changes.map(|left| if left <= WITH_SECONDS { 1 } else { left % 60 + 1 }).min();
        self.wake_at = next.map(|wait| now + Duration::from_secs(wait.into()));
        put(stage, &format!("{DATA}.rows"), rows);
    }
}
