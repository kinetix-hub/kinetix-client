// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The pages of the options that say which keys there are, and the presets. What is changed in them works at once, and
//! "Cancel" brings back what there was.

use std::collections::BTreeSet;

use kinetix_script::HotkeyStep;
use kinetix_ui::Value;

use super::board::{Action, BARS, BUTTONS, OWN, Side, Slot};
use super::presets::Preset;
use super::view::Scene;
use super::windows::{KeyPlace, Kind};
use super::{ActionBars, Reach, vocations};
use crate::hotkeys::{Deed, Does};
use crate::layouts::Layouts;
use crate::stage::Stage;

const DATA: &str = "hotkeys";
const OPTIONS: &str = "options";
const NAMING: &str = "preset-name";
const REMOVING: &str = "remove-preset";
/// Letters looked for.
const LONGEST: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shows {
    Deeds,
    Buttons,
    Own,
}

/// What decides the rows.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Listed {
    shows: Shows,
    is_chat_on: bool,
    search: String,
    language: String,
    changes: u32,
}

/// What there was before the player changed something in the pages.
struct Before {
    presets: Vec<Preset>,
    name: String,
    given: Option<u8>,
}

#[derive(Default)]
pub struct Page {
    listed: Option<Listed>,
    /// The preset that the window has.
    told: Option<(String, Value)>,
    before: Option<Before>,
}

fn path(name: &str) -> String {
    format!("{DATA}.{name}")
}

fn shown(stage: &Stage) -> Option<Shows> {
    if !stage.interface.is_open(OPTIONS) {
        return None;
    }
    match stage.text("options.page").as_str() {
        "hotkeys" => Some(Shows::Deeds),
        "button-hotkeys" => Some(Shows::Buttons),
        "custom-hotkeys" => Some(Shows::Own),
        _ => None,
    }
}

fn is_for_chat_on(stage: &Stage) -> bool {
    stage.text(&path("mode")) != "chat-off"
}

impl ActionBars {
    pub(super) fn close_page(&mut self, stage: &mut Stage) {
        [NAMING, REMOVING].iter().for_each(|window| stage.close(window));
        stage.change(DATA, Value::Nil);
        self.page = Page::default();
    }

    /// From here on "Cancel" comes back to this.
    fn remember(&mut self) {
        if self.page.before.is_none() {
            let (presets, name) = (self.presets.all().to_vec(), self.preset.clone());
            self.page.before = Some(Before { presets, name, given: self.given });
        }
    }

    pub(super) fn follow_page(&mut self, reach: &Reach<'_>, stage: &mut Stage, layouts: &Layouts) {
        if !stage.interface.is_open(OPTIONS) {
            self.page.before = None;
        }
        let Some(shows) = shown(stage) else {
            if self.page.listed.take().is_some() {
                stage.change(&path("rows"), Value::Nil);
            }
            return;
        };
        let chosen = stage.text(&path("preset"));
        if self.page.told.as_ref().is_some_and(|(told, _)| *told != chosen) && self.presets.get(&chosen).is_some() {
            self.remember();
            self.choose(&chosen, layouts);
        }
        self.tell_presets(stage);
        let listed = Listed {
            shows,
            is_chat_on: is_for_chat_on(stage),
            search: stage.text(&path("search")).trim().chars().take(LONGEST).collect::<String>().to_lowercase(),
            language: stage.interface.language().to_owned(),
            changes: self.changes,
        };
        if self.page.listed.as_ref() != Some(&listed) {
            if self.page.listed.as_ref().is_some_and(|before| before.shows != shows) {
                stage.change(&path("chosen"), "".into());
            }
            let rows = rows(&listed, &self.scene(reach, stage));
            stage.change(&path("rows"), Value::List(rows));
            stage.change(&path("full"), self.board.free_own().is_none().into());
            self.page.listed = Some(listed);
        }
    }

    fn tell_presets(&mut self, stage: &mut Stage) {
        let told = (self.preset.clone(), self.preset_names());
        if self.page.told.as_ref() == Some(&told) {
            return;
        }
        if self.page.told.is_none() {
            let mode = if self.is_chat_on { "chat-on" } else { "chat-off" };
            stage.change(&path("mode"), mode.into());
        }
        stage.change(&path("preset"), told.0.as_str().into());
        stage.change(&path("presets"), told.1.clone());
        stage.change(&path("no-more"), self.presets.is_full().into());
        stage.change(&path("only-one"), (self.presets.len() < 2).into());
        self.page.told = Some(told);
    }

    /// Does what was pressed in the pages.
    pub fn change_hotkeys(&mut self, step: HotkeyStep, reach: &Reach<'_>, stage: &mut Stage, layouts: &Layouts) {
        if !self.is_ready() {
            return;
        }
        match step {
            HotkeyStep::Keep => return self.keep_presets(stage),
            HotkeyStep::Restore => return self.restore_presets(layouts),
            _ => self.remember(),
        }
        let chosen = Does::named(&stage.text(&path("chosen")));
        let is_chat_on = is_for_chat_on(stage);
        match step {
            HotkeyStep::EditKey(place) => {
                if let Some(does) = chosen {
                    self.start_key(Kind::Hotkey, KeyPlace { does, place: place.into(), is_chat_on }, reach, stage);
                }
            }
            HotkeyStep::EditAction => {
                if let Some(Does::Press(slot)) =
                    chosen.filter(|does| matches!(does, Does::Press(Slot { bar: OWN, .. })))
                    && let Some(action) = self.board.action(slot)
                {
                    let kind = match action {
                        Action::Use { .. } => Kind::Object,
                        Action::Passive(_) => Kind::Passive,
                        Action::Say { .. } if self.scene(reach, stage).spell(action).is_some() => Kind::Spell,
                        Action::Say { .. } => Kind::Text,
                    };
                    self.start_draft(kind, slot, reach, stage);
                }
            }
            HotkeyStep::NewSpell => self.start_own(Kind::Spell, reach, stage),
            HotkeyStep::NewObject => self.start_own(Kind::Object, reach, stage),
            HotkeyStep::NewText => self.start_own(Kind::Text, reach, stage),
            HotkeyStep::Reset => {
                if let Some(shows) = shown(stage).filter(|shows| *shows != Shows::Own) {
                    self.board.keys.reset(|does| matches!(does, Does::Deed(_)) == (shows == Shows::Deeds));
                    self.keep(layouts);
                }
            }
            HotkeyStep::AddPreset => {
                let buttons = vocations::preset(reach.state.standing().vocation);
                self.name_preset(stage, layouts, |bars, name| bars.presets.add(Preset { name, ..buttons }));
            }
            HotkeyStep::CopyPreset => self.name_preset(stage, layouts, |bars, name| {
                let own = bars.presets.get(&bars.preset).cloned().unwrap_or_default();
                bars.presets.add(Preset { name, ..own })
            }),
            HotkeyStep::RenamePreset => {
                self.name_preset(stage, layouts, |bars, name| bars.presets.rename(&bars.preset, &name));
            }
            HotkeyStep::RemovePreset => {
                let next = self.presets.beside(&self.preset, true).unwrap_or_default().to_owned();
                if self.presets.remove(&self.preset) {
                    self.choose(&next, layouts);
                }
                stage.close(REMOVING);
            }
            HotkeyStep::Keep | HotkeyStep::Restore => {}
        }
    }

    /// Does something with the name in the window, which stays open while it cannot be used.
    fn name_preset(&mut self, stage: &mut Stage, layouts: &Layouts, give: impl FnOnce(&mut Self, String) -> bool) {
        let name = stage.text(&path("naming.text")).trim().to_owned();
        if give(self, name.clone()) {
            self.choose(&name, layouts);
            stage.close(NAMING);
        } else {
            stage.change(&path("naming.wrong"), true.into());
        }
    }

    /// One more action that only has a key.
    fn start_own(&mut self, kind: Kind, reach: &Reach<'_>, stage: &mut Stage) {
        if let Some(slot) = self.board.free_own() {
            self.start_draft(kind, slot, reach, stage);
        }
    }

    /// Chooses the row of an action that was just made, so that its key can be given.
    pub(super) fn show_own(&self, slot: Slot, stage: &mut Stage) {
        if slot.bar == OWN {
            stage.change(&path("chosen"), slot.to_string().into());
        }
    }

    /// Nothing comes back after this.
    fn keep_presets(&mut self, stage: &mut Stage) {
        self.page.before = None;
        for mut preset in self.presets.all().to_vec() {
            preset.forget_keyless();
            self.presets.put(preset);
        }
        let had = self.board.buttons.len();
        self.adopt(&self.preset.clone());
        if self.board.buttons.len() != had {
            stage.change(&path("chosen"), "".into());
        }
    }

    fn restore_presets(&mut self, layouts: &Layouts) {
        if let Some(before) = self.page.before.take() {
            self.presets.restore(before.presets);
            self.adopt(&before.name);
            self.given = before.given;
            self.keep_look(layouts);
        }
    }
}

/// Everything that the page has, with its keys.
fn rows(listed: &Listed, scene: &Scene<'_>) -> Vec<Value> {
    let tr = |key: &str, values: &[(&str, Value)]| scene.interface.translate(key, values);
    let mut all = Vec::new();
    match listed.shows {
        Shows::Deeds => {
            for deed in Deed::all() {
                let text = tr(&format!("hotkeys.deed.{}", deed.name()), &[]);
                // What comes before it says of what the action is.
                let (group, text) = text
                    .split_once(": ")
                    .map_or((String::new(), text.clone()), |(group, text)| (format!("{group}:"), text.into()));
                all.push((Does::Deed(deed), group, text, None));
            }
            all.sort_by_key(|(_, group, text, _)| (group.to_lowercase(), text.to_lowercase()));
        }
        Shows::Buttons | Shows::Own => {
            for slot in slots(listed.shows, listed.is_chat_on, scene) {
                let action = scene.board.action(slot);
                let place = [("place", slot.to_string().into())];
                let group = if slot.bar == OWN { String::new() } else { format!("{}:", tr("actions.button", &place)) };
                let text = match scene.board.button(slot) {
                    Some(super::Button::Many(_)) => tr("actions.menu.many", &[]),
                    Some(super::Button::One(action)) => scene.describe(action),
                    None => tr("hotkeys.empty", &[]),
                };
                let thing = match action {
                    Some(Action::Use { id, .. }) => Some(*id),
                    _ => None,
                };
                all.push((Does::Press(slot), group, text, thing));
            }
        }
    }
    let row = |(does, group, text, thing): (Does, String, String, Option<u16>)| {
        let keys = scene.board.keys.of(does, listed.is_chat_on);
        let [first, second] = keys.map(|key| key.map(|key| key.to_string()).unwrap_or_default());
        let is_meant = [&format!("{group} {text}"), &first, &second]
            .into_iter()
            .any(|text| text.to_lowercase().contains(&listed.search));
        let thing = thing.map(|id| Value::map([("id", u32::from(id).into()), ("amount", 1_u32.into())]));
        is_meant.then(|| {
            Value::map([
                ("id", does.name().into()),
                ("group", group.into()),
                ("text", text.into()),
                ("first", first.into()),
                ("second", second.into()),
                ("thing", thing.unwrap_or_default()),
                ("own", (listed.shows == Shows::Own).into()),
            ])
        })
    };
    all.into_iter().filter_map(row).collect()
}

/// All the buttons of the bars that are seen, and of the others the ones that do something or have a key.
fn slots(shows: Shows, is_chat_on: bool, scene: &Scene<'_>) -> BTreeSet<Slot> {
    let board = scene.board;
    let is_wanted = |bar: u8| (bar == OWN) == (shows == Shows::Own);
    let is_seen = |bar: u8| board.shown.contains(&bar) && !board.hidden.contains(&Side::of(bar));
    let whole =
        (1..=BARS).filter(|&bar| is_seen(bar)).flat_map(|bar| (1..=BUTTONS).map(move |button| Slot::new(bar, button)));
    let used = board.buttons.keys().map(|&(bar, button)| Slot::new(bar, button));
    let with_keys = board.keys.all(is_chat_on).filter_map(|does| match does {
        // A key that stayed from an action that is gone.
        Does::Press(slot) if slot.bar != OWN => Some(slot),
        _ => None,
    });
    whole.chain(used).chain(with_keys).filter(|slot| is_wanted(slot.bar)).collect()
}
