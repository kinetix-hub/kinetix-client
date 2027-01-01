// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The tasks in the window at the side, below the preys.

use kinetix_assets::Races;
use kinetix_protocol::{Bounties, BountyStage, WeeklyTasks};
use kinetix_ui::{Interface, Value};

use super::put;
use crate::cyclopedia::bestiary::{look, name};
use crate::stage::Stage;

pub const WINDOW: &str = "kill-tracker";
pub const BOUNTY: &str = "kill-tracker.bounty";
pub const WEEK: &str = "kill-tracker.week";

fn row(race: u16, (current, required): (u16, u16), is_running: bool, races: &Races, interface: &Interface) -> Value {
    let found = races.find(race);
    let name =
        if race == 0 { interface.translate("kill-tracker.any-creature", &[]) } else { name(found, race).to_string() };
    let numbers = [
        ("name", name.as_str().into()),
        ("current", u32::from(current).into()),
        ("required", u32::from(required).into()),
    ];
    let hint = interface.translate("kill-tracker.task-hint", &numbers);
    let percent = if required > 0 { f64::from(current.min(required)) * 100.0 / f64::from(required) } else { 0.0 };
    let state = match (current == required, is_running) {
        (true, _) => "done",
        (false, true) => "running",
        (false, false) => "expired",
    };
    Value::map([
        ("name", name.into()),
        ("look", look(found, false)),
        ("is-any", (race == 0).into()),
        ("percent", Value::Number(percent)),
        ("state", state.into()),
        ("hint", hint.into()),
    ])
}

fn with(row: Value, name: String, hint: String) -> Value {
    let Value::Map(mut parts) = row else { return row };
    parts.extend([("name".to_owned(), name.into()), ("hint".to_owned(), hint.into())]);
    Value::Map(parts)
}

pub fn show(bounties: Option<&Bounties>, week: Option<&WeeklyTasks>, races: &Races, stage: &mut Stage) {
    let interface = &stage.interface;
    let text = |key: &str| interface.translate(&format!("kill-tracker.{key}"), &[]);
    // While there is more than one, none was chosen yet.
    let chosen = bounties.and_then(|bounties| match &bounties.tasks[..] {
        [task] if task.stage != BountyStage::Offered => Some(task),
        _ => None,
    });
    let bounty = match chosen {
        Some(task) => row(task.race, (task.current, task.required), true, races, interface),
        None => Value::map([
            ("name", text("inactive").into()),
            ("look", Value::Nil),
            ("percent", 0.into()),
            ("state", "running".into()),
            ("hint", text("no-bounty-hint").into()),
        ]),
    };
    let weekly = week.map_or_else(Vec::new, |week| {
        let all = std::iter::once(week.any).chain(week.kills.iter().copied());
        let rows = all.map(|kill| {
            let row = row(kill.race, (kill.current, kill.required), !week.is_choosing, races, interface);
            if week.is_choosing { with(row, text("expired"), text("expired-hint")) } else { row }
        });
        rows.collect()
    });
    put(stage, BOUNTY, bounty);
    put(stage, WEEK, Value::List(weekly));
}
