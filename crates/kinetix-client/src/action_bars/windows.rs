// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The windows that say what a button does and which key it has.

use kinetix_assets::Parameter;
use kinetix_ui::Value;
use winit::keyboard::KeyCode;

use super::board::{Action, How, OWN, Toward};
use super::view::{PASSIVES, Scene, is_used_with, place_of_passive, towards};
use crate::hands::Held;
use crate::hotkeys::{Combo, Does};
use crate::stage::Stage;

const DATA: &str = "assign";
/// Bound to the character, or used with something else.
const WITH_OTHERS: [How; 4] = [How::Own, How::Target, How::Crosshair, How::Cursor];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Spell,
    Object,
    Text,
    Passive,
    Hotkey,
}

impl Kind {
    /// In the menu and in the texts.
    pub fn name(self) -> &'static str {
        match self {
            Self::Spell => "spell",
            Self::Object => "object",
            Self::Text => "text",
            Self::Passive => "passive",
            Self::Hotkey => "hotkey",
        }
    }

    pub fn window(self) -> &'static str {
        match self {
            Self::Spell => "assign-spell",
            Self::Object => "assign-object",
            Self::Text => "assign-text",
            Self::Passive => "assign-passive",
            Self::Hotkey => "edit-hotkey",
        }
    }
}

/// One of the keys of something. The other windows only look at what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPlace {
    pub does: Does,
    /// The first or the second.
    pub place: usize,
    pub is_chat_on: bool,
}

/// The window that is open, what it is for, and what in it was already answered.
pub struct Draft {
    pub kind: Kind,
    pub key: KeyPlace,
    pub object: Option<(u16, u8)>,
    pub combo: Option<Combo>,
    /// The spell that is chosen, and what decides which ones are in the list.
    spell: Option<u16>,
    listed: Option<(String, bool)>,
    /// Whether the object becomes another one when it is worn, which is only looked for once.
    smart: Option<(u16, bool)>,
}

fn path(name: &str) -> String {
    format!("{DATA}.{name}")
}

/// How the windows call something that a key does.
fn called(does: Does, scene: &Scene<'_>) -> String {
    let tr = |key: &str, values: &[(&str, Value)]| scene.interface.translate(key, values);
    match does {
        Does::Deed(deed) => tr(&format!("hotkeys.deed.{}", deed.name()), &[]),
        Does::Press(slot) if slot.bar == OWN => {
            scene.board.action(slot).map_or_else(|| tr("hotkeys.new-action", &[]), |action| scene.describe(action))
        }
        Does::Press(slot) => tr("actions.button", &[("place", slot.to_string().into())]),
    }
}

fn options(names: impl Iterator<Item = (&'static str, String, bool)>) -> Value {
    let option = |(name, text, disabled): (&str, String, bool)| {
        Value::map([("name", name.into()), ("text", text.into()), ("disabled", disabled.into())])
    };
    Value::List(names.map(option).collect())
}

fn chosen_passive(stage: &Stage) -> Option<u8> {
    let chosen = stage.number(&path("chosen"))? as u8;
    PASSIVES.iter().any(|(id, _)| *id == chosen).then_some(chosen)
}

fn follow_passive(scene: &Scene<'_>, stage: &Stage) -> Vec<(String, Value)> {
    let chosen = chosen_passive(stage);
    vec![
        (path("name"), chosen.map_or(Value::Nil, |id| scene.passive(id).into())),
        (path("icon"), chosen.map_or(Value::Nil, place_of_passive)),
        (path("ready"), chosen.is_some().into()),
    ]
}

impl Draft {
    /// Prepares the window, with what there already is.
    pub fn new(kind: Kind, key: KeyPlace, scene: &Scene<'_>) -> (Self, Value) {
        let tr = |key: &str, values: &[(&str, Value)]| scene.interface.translate(&format!("actions.{key}"), values);
        let name = called(key.does, scene);
        let mut draft = Self { kind, key, object: None, combo: None, spell: None, listed: None, smart: None };
        let action = match key.does {
            Does::Press(slot) => scene.board.action(slot),
            Does::Deed(_) => None,
        };
        let caption = tr(&format!("title.{}", kind.name()), &[("name", name.as_str().into())]);
        let mut parts = vec![("caption", caption.into())];
        match kind {
            Kind::Spell => {
                parts.extend([("known", true.into()), ("search", "".into())]);
                if let Some(action @ Action::Say { toward, .. }) = action
                    && let Some((spell, rest)) = scene.spell(action)
                {
                    parts.extend([
                        ("known", scene.state.knows(spell.id).into()),
                        ("chosen", u32::from(spell.id).into()),
                        ("parameter", rest.into()),
                        ("toward", toward.name().into()),
                    ]);
                }
            }
            Kind::Object => {
                if let Some(Action::Use { id, tier, how }) = action {
                    draft.object = Some((*id, *tier));
                    let is_smart = *how == How::Smart;
                    let how = if is_smart { How::Equip } else { *how };
                    parts.extend([("how", how.name().into()), ("smart", is_smart.into())]);
                }
            }
            Kind::Text => {
                let (text, is_sent) = match action {
                    Some(Action::Say { text, is_sent, .. }) => (text.as_str(), *is_sent),
                    _ => ("", true),
                };
                parts.extend([("text", text.into()), ("sent", is_sent.into())]);
            }
            Kind::Passive => {
                let list = PASSIVES.iter().map(|(id, _)| {
                    let name = scene.passive(*id);
                    Value::map([("id", u32::from(*id).into()), ("name", name.into()), ("icon", place_of_passive(*id))])
                });
                parts.push(("passives", Value::List(list.collect())));
                if let Some(Action::Passive(id)) = action {
                    parts.push(("chosen", u32::from(*id).into()));
                }
            }
            Kind::Hotkey => {
                draft.combo = scene.board.keys.of(key.does, key.is_chat_on).get(key.place).copied().flatten();
                let mode = tr(if key.is_chat_on { "chat-on" } else { "chat-off" }, &[]);
                parts.push(("mode", tr("mode", &[("mode", mode.into())]).into()));
                parts.push(("ask", tr("ask-key", &[("name", name.into())]).into()));
            }
        }
        (draft, Value::Map(parts.into_iter().map(|(name, value)| (name.to_owned(), value)).collect()))
    }

    pub fn open(&self, data: Value, stage: &mut Stage) {
        stage.change(DATA, data);
        stage.open_window(self.kind.window());
    }

    pub fn close(stage: &mut Stage, kind: Kind) {
        stage.close(kind.window());
        stage.change(DATA, Value::Nil);
    }

    /// What the window has to show after something changed in it. Only what is different is written.
    pub fn follow(&mut self, scene: &Scene<'_>, stage: &Stage) -> Vec<(String, Value)> {
        match self.kind {
            Kind::Spell => self.follow_spell(scene, stage),
            Kind::Object => self.follow_object(scene, stage),
            Kind::Text => vec![(path("ready"), (!stage.text(&path("text")).trim().is_empty()).into())],
            Kind::Passive => follow_passive(scene, stage),
            Kind::Hotkey => self.follow_hotkey(scene),
        }
    }

    fn follow_spell(&mut self, scene: &Scene<'_>, stage: &Stage) -> Vec<(String, Value)> {
        let mut changes = Vec::new();
        let given = (stage.text(&path("search")).trim().to_lowercase(), stage.is_true(&path("known")));
        if self.listed.as_ref() != Some(&given) {
            let (search, is_known) = &given;
            let is_meant = |name: &str| name.to_lowercase().contains(search);
            let spells = scene.spells.iter().filter(|spell| {
                (!is_known || scene.state.knows(spell.id)) && (is_meant(&spell.name) || is_meant(&spell.words))
            });
            let row = |spell: &kinetix_assets::Spell| {
                let level = scene.interface.translate("actions.level", &[("level", spell.level.into())]);
                Value::map([
                    ("id", u32::from(spell.id).into()),
                    ("name", spell.name.as_str().into()),
                    ("words", spell.words.as_str().into()),
                    ("icon", spell.icon.map_or(Value::Nil, |icon| u32::from(icon).into())),
                    ("group", (spell.group as u32).checked_sub(1).map_or(Value::Nil, Value::from)),
                    ("level", level.into()),
                ])
            };
            changes.push((path("spells"), Value::List(spells.map(row).collect())));
            self.listed = Some(given);
        }
        let chosen = stage.number(&path("chosen")).and_then(|id| scene.spells.get(id as u16));
        if let Some(spell) = chosen.filter(|spell| self.spell != Some(spell.id)) {
            // What was chosen for another one says nothing about this.
            if self.spell.is_some() {
                changes.push((path("parameter"), "".into()));
            }
            let own = towards(spell);
            let now = Toward::named(&stage.text(&path("toward")));
            let toward =
                if self.spell.is_none() && own.contains(&now) { now } else { own.first().copied().unwrap_or(now) };
            let kind = if spell.is_aimed { "aimed" } else { "turned" };
            let text = |toward: &Toward| {
                let text = scene.interface.translate(&format!("actions.{kind}.{}", toward.name()), &[]);
                (toward.name(), text, false)
            };
            changes.extend([
                (path("toward"), toward.name().into()),
                (path("options"), options(own.iter().map(text))),
                (path("has-options"), (!own.is_empty()).into()),
                (path("has-parameter"), (spell.parameter != Parameter::None).into()),
                (path("parameter-hint"), spell.parameter.hint().into()),
                (path("name"), spell.name.as_str().into()),
                (path("words"), spell.words.as_str().into()),
                (path("icon"), spell.icon.map_or(Value::Nil, |icon| u32::from(icon).into())),
                (path("ready"), true.into()),
            ]);
            self.spell = Some(spell.id);
        }
        changes
    }

    fn follow_object(&mut self, scene: &Scene<'_>, stage: &Stage) -> Vec<(String, Value)> {
        let Some((id, tier)) = self.object else {
            return vec![(path("options"), self.ways(scene)), (path("ready"), false.into())];
        };
        let can_be_smart = match self.smart {
            Some((known, can)) if known == id => can,
            _ => scene.files.changes_when_worn(id),
        };
        self.smart = Some((id, can_be_smart));
        let possible = self.possible(scene);
        let how = How::named(&stage.text(&path("how"))).filter(|how| possible.contains(how));
        let how = how.or_else(|| self.first_way(scene));
        let mut thing = vec![("id", u32::from(id).into()), ("amount", 1_u32.into())];
        if tier > 0 {
            thing.push(("tier", u32::from(tier).into()));
        }
        let thing = Value::Map(thing.into_iter().map(|(name, value)| (name.to_owned(), value)).collect());
        vec![
            (path("thing"), thing),
            (path("options"), self.ways(scene)),
            (path("how"), how.map_or(Value::Nil, |how| how.name().into())),
            (path("can-be-smart"), can_be_smart.into()),
            (path("ready"), how.is_some().into()),
        ]
    }

    fn possible(&self, scene: &Scene<'_>) -> Vec<How> {
        let Some((id, _)) = self.object else { return Vec::new() };
        let is_worn = scene.files.object(id).is_some_and(|object| object.flags.has(kinetix_assets::Flags::WORN));
        let used = if is_used_with(scene.files, id) { WITH_OTHERS.to_vec() } else { vec![How::Use] };
        used.into_iter().chain(is_worn.then_some(How::Equip)).collect()
    }

    // ASSUMED(15.40): what is used with others begins with the crosshair, and what is worn is put on.
    fn first_way(&self, scene: &Scene<'_>) -> Option<How> {
        let possible = self.possible(scene);
        [How::Crosshair, How::Equip, How::Use].into_iter().find(|how| possible.contains(how))
    }

    fn ways(&self, scene: &Scene<'_>) -> Value {
        let possible = self.possible(scene);
        let all = WITH_OTHERS.into_iter().chain([How::Equip, How::Use]);
        options(all.map(|how| {
            let text = scene.interface.translate(&format!("actions.way.{}", how.name()), &[]);
            (how.name(), text, !possible.contains(&how))
        }))
    }

    fn follow_hotkey(&self, scene: &Scene<'_>) -> Vec<(String, Value)> {
        let KeyPlace { does, place, is_chat_on } = self.key;
        let other = self.combo.and_then(|combo| scene.board.keys.does(combo, is_chat_on));
        let is_taken = self.combo.is_some_and(|combo| !does.takes(combo, is_chat_on));
        let has_it = self.combo == scene.board.keys.of(does, is_chat_on).get(place).copied().flatten();
        let warning = match other {
            _ if self.combo.is_some_and(|combo| combo.is_fixed(is_chat_on)) => "taken-forever",
            _ if is_taken => "needs-single",
            Some(_) if !has_it => "taken",
            _ => "",
        };
        let warning = if warning.is_empty() {
            String::new()
        } else {
            scene.interface.translate(&format!("actions.{warning}"), &[])
        };
        vec![
            (path("key"), self.combo.map(|combo| combo.to_string()).unwrap_or_default().into()),
            (path("warning"), warning.into()),
            (path("ready"), (self.combo.is_some() && !is_taken).into()),
        ]
    }

    /// Takes the key that was pressed as the one that is chosen.
    pub fn capture(&mut self, code: KeyCode, held: Held) {
        if let Some(combo) = Combo::new(code, held) {
            self.combo = Some(combo);
        }
    }

    /// What was chosen, when it is enough for an action.
    pub fn action(&self, scene: &Scene<'_>, stage: &Stage) -> Option<Action> {
        match self.kind {
            Kind::Spell => {
                let spell = scene.spells.get(stage.number(&path("chosen"))? as u16)?;
                let parameter = stage.text(&path("parameter")).replace('"', "");
                let words = match parameter.trim() {
                    rest if rest.is_empty() || spell.parameter == Parameter::None => spell.words.clone(),
                    rest => format!("{} \"{rest}\"", spell.words),
                };
                Action::say(&words, true, Toward::named(&stage.text(&path("toward"))))
            }
            Kind::Object => {
                let (id, tier) = self.object?;
                let how = How::named(&stage.text(&path("how"))).filter(|how| self.possible(scene).contains(how))?;
                let is_smart = how == How::Equip && stage.is_true(&path("smart")) && scene.files.changes_when_worn(id);
                Some(Action::Use { id, tier, how: if is_smart { How::Smart } else { how } })
            }
            Kind::Text => Action::say(&stage.text(&path("text")), stage.is_true(&path("sent")), Toward::Ahead),
            Kind::Passive => chosen_passive(stage).map(Action::Passive),
            Kind::Hotkey => None,
        }
    }
}
