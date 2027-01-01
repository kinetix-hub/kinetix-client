// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The windows that change one of the list, and that ask for a name.

use kinetix_protocol::{Vip, VipRequest};
use kinetix_state::Vips;
use kinetix_ui::Value;

use crate::stage::Stage;

pub const EDIT: &str = "vip-edit";
pub const NAME: &str = "vip-name";
/// Icons that there are.
const ICONS: u32 = 11;

/// What the window in front is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Name,
    Group,
    GroupName(u8),
    Change(u32),
    /// It only tells that there can be no more groups.
    Nothing,
}

pub fn edit(vip: &Vip, vips: &Vips, stage: &mut Stage) {
    let mut groups: Vec<_> = vips.groups().iter().collect();
    groups.sort_by_key(|group| group.name.to_lowercase());
    let groups = groups.into_iter().map(|group| {
        Value::map([
            ("number", u32::from(group.number).into()),
            ("name", group.name.as_str().into()),
            ("is-in", vip.groups.contains(&group.number).into()),
        ])
    });
    let value = Value::map([
        ("name", vip.name.as_str().into()),
        ("icons", Value::List((0..ICONS).map(Value::from).collect())),
        ("icon", vip.icon.into()),
        ("about", vip.about.as_str().into()),
        ("tells", vip.tells.into()),
        ("groups", Value::List(groups.collect())),
    ]);
    stage.close(NAME);
    stage.change(EDIT, value);
    stage.open_window(EDIT);
}

pub fn ask(asked: Asked, text: &str, vips: &Vips, stage: &mut Stage) {
    let about = match asked {
        Asked::Group => "group",
        Asked::GroupName(_) => "group-name",
        Asked::Nothing => "full",
        Asked::Name | Asked::Change(_) => "vip",
    };
    let value = Value::map([
        ("about", about.into()),
        ("text", text.into()),
        ("writes", (asked != Asked::Nothing).into()),
        ("free", u32::from(vips.free()).into()),
    ]);
    stage.close(EDIT);
    stage.change(NAME, value);
    stage.open_window(NAME);
}

/// What the player wrote or chose.
pub fn answer(asked: Asked, vips: &Vips, stage: &mut Stage) -> Option<VipRequest> {
    stage.close(NAME);
    stage.close(EDIT);
    let text = stage.text(&format!("{NAME}.text")).trim().to_owned();
    let has_text = !text.is_empty();
    match asked {
        Asked::Name => has_text.then_some(VipRequest::Add(text)),
        Asked::Group => has_text.then_some(VipRequest::AddGroup(text)),
        Asked::GroupName(number) => {
            let is_same = vips.groups().iter().any(|group| group.number == number && group.name == text);
            (has_text && !is_same).then_some(VipRequest::NameGroup(number, text))
        }
        Asked::Change(number) => {
            vips.get(number)?;
            let value = stage.value(EDIT);
            let Some(Value::List(groups)) = value.get("groups") else { return None };
            let is_in = |group: &&Value| group.get("is-in") == Some(&Value::Bool(true));
            let groups = groups.iter().filter(is_in);
            Some(VipRequest::Change {
                number,
                about: stage.text(&format!("{EDIT}.about")),
                icon: stage.number(&format!("{EDIT}.icon")).unwrap_or_default() as u32,
                tells: stage.is_true(&format!("{EDIT}.tells")),
                groups: groups.filter_map(|group| Some(group.get("number")?.number()? as u8)).collect(),
            })
        }
        Asked::Nothing => None,
    }
}
