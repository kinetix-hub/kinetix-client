// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The buttons below the inventory that open the windows: which ones there are, in which order, and which are pressed.

use kinetix_ui::Value;
use toml::Value as Kind;

use crate::battle::Battle;
use crate::layouts::Layouts;
use crate::pvp;
use crate::stage::Stage;

const WINDOW: &str = "button-bar";
const DATA: &str = "button-bar";
const PART: &str = "button-bar";
/// A server without guilds has no button for them, and the button calls while something waits for an answer.
const GUILD: &str = "guild";
/// What makes each button shine: a perk of the weapon in the hand that may be picked, a reward to take, and
/// an invitation or a friend that is new.
const SHINES: [(&str, &str); 3] =
    [("proficiency", "proficiency.held.may-pick"), ("reward-wall", "rewards.shines"), ("social", "social.shines")];
const IS_OPEN: &str = "layout.button-bar.open";
/// The part of the options with both lists.
const OPTION: &str = "button-bar";
const LISTS: [&str; 2] = ["shown", "hidden"];

#[derive(Default)]
pub struct ButtonBar {
    is_open: bool,
}

impl ButtonBar {
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        // ASSUMED(15.40): whether the official client begins with the buttons in sight.
        self.is_open = layouts.read(PART).and_then(|kept| kept.as_bool()).unwrap_or(true);
        stage.change(IS_OPEN, self.is_open.into());
        stage.open_window(WINDOW);
    }

    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        stage.change(DATA, Value::Nil);
    }

    pub fn update(&mut self, battle: &Battle, stage: &mut Stage, layouts: &Layouts) {
        let mut shown = names(&stage.value(&format!("options.{OPTION}.{}", LISTS[0])));
        shown.retain(|name| name != GUILD || stage.is_true("guild.is-on"));
        let shines = |name: &str| SHINES.iter().any(|(button, path)| *button == name && stage.is_true(path));
        let calls_closed = shown.iter().any(|name| shines(name));
        let button = |name: String| {
            let is_open = stage.interface.is_open(&window_of(&name, battle));
            let calls = name == GUILD && stage.is_true("guild.calls");
            let shines = shines(&name);
            Value::map([
                ("name", name.into()),
                ("is-open", is_open.into()),
                ("calls", calls.into()),
                ("shines", shines.into()),
            ])
        };
        let buttons = shown.into_iter().map(button).collect();
        stage.change(&format!("{DATA}.calls-closed"), (calls_closed && !stage.is_true(IS_OPEN)).into());
        stage.change(&format!("{DATA}.buttons"), Value::List(buttons));
        let is_open = stage.is_true(IS_OPEN);
        if is_open != self.is_open {
            layouts.keep(PART, Some(Kind::Boolean(is_open)));
            self.is_open = is_open;
        }
    }
}

/// Each button is named after what a key does, and most of them after its window too.
fn window_of(button: &str, battle: &Battle) -> String {
    match button {
        "battle" => battle.window(),
        "party-list" => Battle::party_window(),
        "unjust-points" => pvp::UNJUST.to_owned(),
        // It stays as it is while the page is open, as in the official client.
        "manage" => String::new(),
        name => name.to_owned(),
    }
}

fn names(list: &Value) -> Vec<String> {
    let Value::List(list) = list else { return Vec::new() };
    list.iter().filter_map(|name| if let Value::Text(name) = name { Some(name.clone()) } else { None }).collect()
}

/// Every button is in one of the lists, and only once, whatever the file says. One that came with a newer client is
/// seen, after the others.
pub fn complete(options: &mut Value, first: &Value) {
    let read = |from: &Value, list| from.get(OPTION).and_then(|lists| lists.get(list)).map(names).unwrap_or_default();
    let known: Vec<String> = LISTS.into_iter().flat_map(|list| read(first, list)).collect();
    let mut seen: Vec<String> = Vec::new();
    let [mut shown, hidden] = LISTS.map(|list| {
        let mut kept = read(options, list);
        kept.retain(|name| {
            let is_right = known.contains(name) && !seen.contains(name);
            if is_right {
                seen.push(name.clone());
            }
            is_right
        });
        kept
    });
    shown.extend(known.into_iter().filter(|name| !seen.contains(name)));
    if let Value::Map(options) = options {
        let list = |names: Vec<String>| Value::List(names.into_iter().map(Value::from).collect());
        options.insert(OPTION.into(), Value::map([(LISTS[0], list(shown)), (LISTS[1], list(hidden))]));
    }
}

#[cfg(test)]
mod tests;
