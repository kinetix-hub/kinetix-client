// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is around the wheel in its window: the title, the tabs, the points that are left, the presets and the buttons.

use kinetix_assets::Appearances;
use kinetix_ui::Value;

use super::board;
use super::mods;
use super::presets::{self, Presets};
use super::view::View;
use super::words::Words;

impl Words<'_> {
    fn number(&self, number: u32) -> Value {
        self.interface.number(number.into()).into()
    }

    /// How many points are left, and where each one came from.
    pub fn points(&self, view: &View, files: &Appearances) -> Value {
        let wheel = &view.wheel;
        let all_mods = mods::basic_mods().count() + mods::supreme_mods(wheel.vocation).count();
        let mut told = vec![
            self.with("selection.points-level", &[("level", self.number(wheel.level_points.into()))]),
            self.with(
                "selection.points-mods",
                &[("own", self.number(mods::best_grades(wheel))), ("most", self.number(all_mods as u32))],
            ),
            self.with("selection.points-extra", &[("extra", self.number(wheel.extra_points.into()))]),
        ];
        if !wheel.scrolls.is_empty() {
            told.push(self.text("selection.points-scrolls"));
        }
        told.extend(wheel.scrolls.iter().map(|(thing, points)| {
            let values = [("name", files.name(*thing).into()), ("points", self.number((*points).into()))];
            self.with("selection.points-scroll", &values)
        }));
        if wheel.has_shrines {
            told.push(self.text("selection.points-shrines"));
        }
        if wheel.bought > 0 {
            told.push(self.with("selection.points-bought", &[("points", self.number(wheel.bought.into()))]));
        }
        let (left, all) = (self.interface.number(view.left().into()), self.interface.number(view.total().into()));
        Value::map([("text", format!("{left} / {all}").into()), ("hint", told.join("\n").into())])
    }

    /// The title, the tabs and what the page tells when nothing is pointed at.
    pub fn head(&self, view: &View, has_premium: bool) -> Value {
        let name = if view.name.is_empty() { self.text("someone") } else { view.name.clone() };
        let title = match (view.is_own, view.is_preview()) {
            (false, _) => self.with("title-of", &[("name", name.as_str().into())]),
            (true, true) => self.text("title-preview"),
            (true, false) => self.text("title"),
        };
        let (is_warning, told) = match (view.is_own, has_premium) {
            (false, _) => (true, self.with("information.of", &[("name", name.into())])),
            (true, false) => (true, self.text("information.no-premium")),
            (true, true) => {
                let [one, two] = ["right-click", "right-click-steps"].map(|key| self.text(&format!("selection.{key}")));
                (false, format!("{one}\n\n{two}"))
            }
        };
        let can_manage = view.rights(has_premium).can_take;
        let when = |is_true: bool, key: &str| if is_true { self.text(key) } else { String::new() };
        let tab = |name: &str, why: String, notice: String| {
            Value::map([("name", name.into()), ("why", why.into()), ("notice", notice.into())])
        };
        let empty = when(view.is_own && view.has_empty_vessel(), "tab.atelier-empty");
        let pages = vec![
            tab("wheel", String::new(), String::new()),
            tab("atelier", when(!view.is_own, "tab.atelier-locked"), empty),
            tab("workshop", when(!view.is_own, "tab.workshop-locked"), String::new()),
        ];
        let sides = vec![
            tab("information", String::new(), String::new()),
            tab("presets", when(!can_manage, "presets.locked"), String::new()),
        ];
        Value::map([
            ("title", title.into()),
            ("pages", Value::List(pages)),
            ("sides", Value::List(sides)),
            ("told", told.into()),
            ("is-warning", is_warning.into()),
            ("is-own", view.is_own.into()),
            ("can-change", (view.is_own && !view.is_preview()).into()),
            ("needs-premium", (view.is_own && !has_premium).into()),
            (
                "click",
                self.text(if can_manage { "selection.right-click" } else { "selection.right-click-fill" }).into(),
            ),
        ])
    }

    /// The money, the presets and the buttons below.
    pub fn foot(&self, view: &View, presets: &Presets, purse: [u64; 3], is_changed: bool) -> Value {
        let is_dirty = view.is_dirty();
        let can_reset = view.rights(true).can_take;
        let has_presets = view.is_own && !view.is_preview();
        let all = presets.all.iter().enumerate().map(|(at, preset)| {
            Value::map([
                ("number", (at as f64).into()),
                ("name", preset.name.as_str().into()),
                ("points", self.number(board::sum(&preset.plan.points))),
                ("is-current", (at == presets.current).into()),
            ])
        });
        let all = Value::List(all.filter(|_| has_presets).collect());
        let current = presets.current().filter(|_| has_presets).map_or(Value::Nil, |own| own.name.as_str().into());
        let [gold, lesser, greater] = purse.map(|amount| Value::Number(amount as f64));
        let when = |is_wrong: bool, key: &str| if is_wrong { self.text(key) } else { String::new() };
        let is_full = presets.all.len() >= presets::MOST;
        Value::map([
            ("gold", gold),
            ("lesser", lesser),
            ("greater", greater),
            ("preset", current),
            ("presets", all),
            ("is-dirty", is_dirty.into()),
            ("is-changed", is_changed.into()),
            ("apply-why", when(!is_dirty, "no-changes").into()),
            ("save-why", when(!is_changed, "no-changes").into()),
            ("reset-why", when(!can_reset, "not-here").into()),
            ("room-why", when(is_full, "presets.most").into()),
            ("delete-why", when(presets.all.len() < 2, "presets.last").into()),
        ])
    }
}
