// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The list of the characters that the player wants to know about: who is there, what was written about each one and the
//! groups they are in.

mod dialogs;
mod list;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use kinetix_protocol::{Message, Order, VipNews, VipRequest, VipState};
use kinetix_state::State;
use kinetix_ui::Value;

use crate::hands;
use crate::layouts::Layouts;
use crate::stage::Stage;
use dialogs::{Asked, EDIT, NAME};
use list::Sorting;

pub const WINDOW: &str = "vip-list";
const DATA: &str = "vips";
/// What the player does in the windows.
const CHOICE: &str = "vip-choice";
/// How the list is sorted, which stays for the next time.
const LAYOUT: &str = "layout.vips";
const PART: &str = "vips";
/// How long the name of who just came is lit.
// ASSUMED(15.40): the official client was not seen doing it.
const LIT: Duration = Duration::from_secs(1);
/// What is heard when one of them comes and when it goes. The official client plays them by itself.
const ENTERS: u32 = 2807;
const LEAVES: u32 = 2806;
const NEEDS_PREMIUM: &str = "You need to have Premium Time to use this feature.";

#[derive(Default)]
pub struct Vips {
    sorting: Sorting,
    /// How each one was the last time.
    states: BTreeMap<u32, VipState>,
    /// Who just came, and until when its name is lit.
    lit: BTreeMap<u32, Instant>,
    came: Vec<u32>,
    heard: Vec<u32>,
    asked: Option<Asked>,
    /// What the list has now: how often it changed, and the language.
    shown: Option<(u32, String)>,
    is_stale: bool,
    greets: bool,
    /// What is told to the player, as when the server tells it.
    told: Vec<String>,
}

pub(super) fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    let path = format!("{CHOICE}.{name}");
    let value = stage.value(&path);
    if value == Value::Nil {
        return None;
    }
    stage.change(&path, Value::Nil);
    Some(value)
}

impl Vips {
    pub fn hear(&mut self, message: &Message, now: Instant) {
        let Message::Vips(news) = message else { return };
        match &**news {
            VipNews::Told(vip) => drop(self.states.insert(vip.number, vip.state)),
            VipNews::Moved { number, state } => {
                let before = self.states.insert(*number, *state);
                let was_away = matches!(before, Some(VipState::Offline | VipState::Pending));
                if was_away && *state == VipState::Online {
                    self.lit.insert(*number, now + LIT);
                    self.came.push(*number);
                } else {
                    self.lit.remove(number);
                }
                let was_there = matches!(before, Some(VipState::Online | VipState::Training));
                match state {
                    VipState::Online | VipState::Training if was_away => self.heard.push(ENTERS),
                    VipState::Offline if was_there => self.heard.push(LEAVES),
                    _ => {}
                }
            }
            VipNews::Groups { .. } => {}
        }
    }

    pub fn open(&mut self, layouts: &Layouts) {
        self.sorting = Sorting::read(layouts.read(PART).as_ref());
        (self.greets, self.is_stale) = (true, true);
    }

    pub fn close(&mut self, stage: &mut Stage) {
        *self = Self::default();
        for data in [DATA, LAYOUT, CHOICE, EDIT, NAME] {
            stage.change(data, Value::Nil);
        }
        for window in [EDIT, NAME] {
            stage.close(window);
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.lit.values().min().copied()
    }

    pub fn take_told(&mut self) -> Vec<String> {
        std::mem::take(&mut self.told)
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: Instant, state: &State, stage: &mut Stage, layouts: &Layouts) -> Vec<Order> {
        self.follow_sorting(stage, layouts);
        let request = self.obey(state, stage);
        std::mem::take(&mut self.heard).into_iter().for_each(|sound| stage.interface.sound(sound));
        for number in std::mem::take(&mut self.came) {
            if let Some(vip) = state.vips().get(number).filter(|vip| vip.tells) {
                let name = [("name", vip.name.as_str().into())];
                self.told.push(stage.interface.translate("vips.came", &name));
            }
        }
        let lit = self.lit.len();
        self.lit.retain(|_, until| *until > now);
        let shown = (state.vips().changes(), stage.interface.language().to_owned());
        if std::mem::take(&mut self.is_stale) || lit != self.lit.len() || self.shown.as_ref() != Some(&shown) {
            let is_lit = |number| self.lit.contains_key(&number);
            stage.change(DATA, list::shown(state.vips(), self.sorting, is_lit, &stage.interface));
            self.shown = Some(shown);
        }
        request.map(Order::Vip).into_iter().collect()
    }

    fn follow_sorting(&mut self, stage: &mut Stage, layouts: &Layouts) {
        if std::mem::take(&mut self.greets) {
            stage.change(LAYOUT, self.sorting.value());
        }
        let mut sorting = self.sorting;
        sorting.hides_away = stage.is_true(&format!("{LAYOUT}.hides-away"));
        sorting.shows_groups = stage.is_true(&format!("{LAYOUT}.shows-groups"));
        if let Some(Value::Text(by)) = take(stage, "sort") {
            sorting.sort_by(&by);
        }
        if sorting != self.sorting {
            (self.sorting, self.is_stale) = (sorting, true);
            layouts.keep(PART, Some(sorting.kept()));
            stage.change(LAYOUT, sorting.value());
        }
    }

    fn obey(&mut self, state: &State, stage: &mut Stage) -> Option<VipRequest> {
        let vips = state.vips();
        let number = |value: Value| value.number().map(|number| number as u32);
        if let Some(number) = take(stage, "remove").and_then(number) {
            return vips.get(number).map(|vip| VipRequest::Remove(vip.number));
        }
        if let Some(number) = take(stage, "remove-group").and_then(number) {
            let group = vips.groups().iter().find(|group| u32::from(group.number) == number && group.is_own)?;
            return Some(VipRequest::RemoveGroup(group.number));
        }
        if let Some(vip) = take(stage, "copy").and_then(number).and_then(|number| vips.get(number)) {
            hands::copy(vip.name.clone());
        }
        if let Some(vip) = take(stage, "edit").and_then(number).and_then(|number| vips.get(number)) {
            dialogs::edit(vip, vips, stage);
            self.asked = Some(Asked::Change(vip.number));
        }
        if let Some(Value::Text(what)) = take(stage, "add") {
            let asked = match what.as_str() {
                "vip" => Asked::Name,
                _ if vips.free() > 0 => Asked::Group,
                // ASSUMED(15.40): only accounts with premium can make groups, so the others are told of it instead.
                _ if state.standing().has_premium => Asked::Nothing,
                _ => {
                    self.told.push(NEEDS_PREMIUM.to_owned());
                    return None;
                }
            };
            dialogs::ask(asked, "", vips, stage);
            self.asked = Some(asked);
        }
        if let Some(number) = take(stage, "name-group").and_then(number) {
            let group = vips.groups().iter().find(|group| u32::from(group.number) == number && group.is_own)?;
            let asked = Asked::GroupName(group.number);
            dialogs::ask(asked, &group.name, vips, stage);
            self.asked = Some(asked);
        }
        let agrees = take(stage, "agreed").is_some();
        if agrees { dialogs::answer(self.asked.take()?, vips, stage) } else { None }
    }
}
