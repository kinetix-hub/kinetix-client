// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The outfits, the mounts and the familiars of the character.

use kinetix_protocol::{Look, Looks, Origin};
use kinetix_ui::Value;

use super::{CHOICE, DATA, chosen, number, put};
use crate::stage::Stage;

const KINDS: [&str; 3] = ["outfits", "mounts", "familiars"];
const ALL: &str = "all";
const STANDARD: &str = "standard";
const STORE: &str = "store";

#[derive(Default)]
pub struct LookPage {
    told: Looks,
    /// The kind and the origin of those that are seen.
    given: Option<(&'static str, &'static str)>,
}

/// Where those of a kind may come from.
fn origins(kind: &str) -> &'static [&'static str] {
    match kind {
        "mounts" => &[ALL, "quest", STORE],
        "familiars" => &[ALL, STANDARD, "quest"],
        _ => &[ALL, STANDARD, "quest", STORE],
    }
}

fn origin_name(origin: Origin) -> &'static str {
    match origin {
        Origin::Standard => STANDARD,
        Origin::Quest => "quest",
        Origin::Store => STORE,
    }
}

impl LookPage {
    pub fn hear(&mut self, told: &Looks) {
        (self.told, self.given) = (told.clone(), None);
    }

    pub fn update(&mut self, stage: &mut Stage) {
        let kind = chosen(stage, &format!("{CHOICE}.looks.kind"), &KINDS);
        let origin = format!("{CHOICE}.looks.origin");
        // As in the official page, only the mounts keep what was chosen for the kind of before.
        if self.given.is_some_and(|(before, _)| before != kind) && kind != "mounts" {
            stage.change(&origin, ALL.into());
        }
        let origin = chosen(stage, &origin, origins(kind));
        if self.given == Some((kind, origin)) {
            return;
        }
        self.given = Some((kind, origin));
        put(stage, &format!("{DATA}.looks"), self.shown(kind, origin));
    }

    fn shown(&self, kind: &'static str, origin: &str) -> Value {
        let (all, colors) = match kind {
            "mounts" => (&self.told.mounts, self.told.mount_colors),
            "familiars" => (&self.told.familiars, self.told.colors),
            _ => (&self.told.outfits, self.told.colors),
        };
        let colors = Value::List(colors.map(|color| u32::from(color).into()).into());
        let seen = all.iter().filter(|look| origin == ALL || origin_name(look.origin) == origin);
        let line = |look: &Look| {
            let seen = [
                ("outfit", number(look.number)),
                ("colors", colors.clone()),
                ("addons", u32::from(look.addons).into()),
            ];
            Value::map([
                ("name", look.name.as_str().into()),
                ("look", Value::map(seen)),
                ("is-of-store", (look.origin == Origin::Store).into()),
            ])
        };
        Value::map([
            ("kind", kind.into()),
            ("origins", Value::List(origins(kind).iter().map(|origin| (*origin).into()).collect())),
            ("lines", Value::List(seen.map(line).collect())),
        ])
    }
}
