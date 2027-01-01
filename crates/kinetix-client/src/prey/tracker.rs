// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The preys in the window at the side, which stay in sight while the character hunts.

use kinetix_protocol::{PreyRenewal, PreyState};
use kinetix_ui::{Interface, Value};

use super::slot::Slot;
use super::{Money, bonus_name, put, words};
use crate::battle::look_of;
use crate::stage::Stage;

pub const WINDOW: &str = "kill-tracker";
pub const DATA: &str = "kill-tracker";

fn hint(slot: &Slot, renewal: &str, interface: &Interface) -> String {
    if slot.quarry().is_none() {
        return interface.translate("kill-tracker.inactive-hint", &[]);
    }
    let lines = [
        words::of_active(slot, interface),
        interface.translate(&format!("kill-tracker.renewal.{renewal}"), &[]),
        words::of_bonus(slot, interface),
        String::new(),
        interface.translate("kill-tracker.open-prey", &[]),
    ];
    lines.join("\n")
}

pub fn show(slots: &[Option<Slot>], money: Money, stage: &mut Stage) {
    let open = slots.iter().flatten().filter(|slot| !matches!(slot.state, PreyState::Locked { .. }));
    let rows = open.map(|slot| {
        let quarry = slot.quarry();
        let inactive = || stage.interface.translate("prey.inactive", &[]);
        let renewal = match slot.renewal {
            PreyRenewal::None => "none",
            PreyRenewal::Bonus => "bonus",
            PreyRenewal::Lock => "lock",
        };
        let fails = if money.has(slot.renewal) { "" } else { "-failing" };
        Value::map([
            ("name", quarry.map_or_else(inactive, |quarry| quarry.name.clone()).into()),
            ("look", quarry.map_or(Value::Nil, |quarry| look_of(&quarry.outfit))),
            ("bonus", bonus_name(slot.bonus()).into()),
            ("percent", slot.percent().into()),
            ("renewal", format!("{renewal}{fails}").into()),
            ("hint", hint(slot, renewal, &stage.interface).into()),
        ])
    });
    let rows = Value::List(rows.collect());
    put(stage, &format!("{DATA}.preys"), rows);
}
