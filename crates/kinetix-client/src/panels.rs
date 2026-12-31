// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bars at the sides of the game and the panels in them: what the player chose is remembered.

use std::time::{Duration, Instant};

use kinetix_ui::{Corner, MOST_BARS, PanelPlace, Side, Value};
use toml::{Table, Value as Kind};

use crate::layouts::Layouts;
use crate::stage::Stage;

const WINDOW: &str = "sidebars";
/// How long it tells that a panel was closed.
const NOTICE: Duration = Duration::from_secs(5);
/// More than any screen has. What the file says may be anything.
const MOST: f64 = 20_000.0;

#[derive(Default)]
pub struct Panels {
    notice_until: Option<Instant>,
}

impl Panels {
    /// Shows what the player had the last time.
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let read = layouts.read("panels");
        let table = read.as_ref().and_then(Kind::as_table);
        let bars = |name| table?.get(name).and_then(Kind::as_integer).and_then(|bars| usize::try_from(bars).ok());
        stage.interface.set_bars(bars("left").unwrap_or(0), bars("right").unwrap_or(1));
        let places = table.and_then(|table| table.get("list")?.as_array()).into_iter().flatten();
        stage.interface.restore_panels(places.filter_map(read_place).collect());
        stage.interface.take_panel_changes();
        show(stage);
        if !stage.interface.is_open(WINDOW) {
            stage.open_window(WINDOW);
        }
    }

    /// What was open is of who played, and not of the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        stage.change("layout.sidebars.closed", Value::Nil);
        self.notice_until = None;
        stage.interface.forget_panels();
    }

    /// When the notice has to go away.
    pub fn wake_at(&self) -> Option<Instant> {
        self.notice_until
    }

    pub fn update(&mut self, now: Instant, stage: &mut Stage, layouts: &Layouts) {
        if !stage.interface.is_open(WINDOW) {
            return;
        }
        // The buttons, a script and an addon all ask in the same way.
        let asked = |name: &str| stage.text(&format!("layout.sidebars.{name}")).parse::<f64>().ok();
        let (left, right) = stage.interface.bars();
        let bars = |asked: Option<f64>, now| asked.map_or(now, |asked| asked.clamp(0.0, MOST_BARS as f64) as usize);
        let wanted = (bars(asked("left"), left), bars(asked("right"), right));
        if wanted != (left, right) {
            stage.interface.set_bars(wanted.0, wanted.1);
        }
        show(stage);

        let closed = stage.interface.take_closed_panels();
        if !closed.is_empty() {
            stage.change("layout.sidebars.closed", Value::Text(closed.join(", ")));
            self.notice_until = Some(now + NOTICE);
        } else if self.notice_until.is_some_and(|until| until <= now) {
            stage.change("layout.sidebars.closed", Value::Nil);
            self.notice_until = None;
        }
        if stage.interface.take_panel_changes() {
            keep(stage, layouts);
        }
    }
}

fn keep(stage: &Stage, layouts: &Layouts) {
    let (left, right) = stage.interface.bars();
    let mut table = Table::new();
    table.insert("left".into(), (left as i64).into());
    table.insert("right".into(), (right as i64).into());
    let places = stage.interface.panel_places();
    table.insert("list".into(), Kind::Array(places.iter().map(write_place).collect()));
    layouts.keep("panels", Some(table.into()));
}

/// Tells the windows how many bars there are and what the buttons can do.
fn show(stage: &mut Stage) {
    let (left, right) = stage.interface.bars();
    for (name, side, bars) in [("left", Side::Left, left), ("right", Side::Right, right)] {
        let (add, remove) = (stage.interface.can_add_bar(side), stage.interface.can_remove_bar(side));
        stage.change(&format!("layout.sidebars.{name}"), Value::Number(bars as f64));
        stage.change(&format!("layout.sidebars.can-add-{name}"), Value::Bool(add));
        stage.change(&format!("layout.sidebars.can-remove-{name}"), Value::Bool(remove));
    }
}

fn write_place(place: &PanelPlace) -> Kind {
    let mut table = Table::new();
    table.insert("name".into(), place.name.clone().into());
    table.insert("side".into(), if place.side == Side::Left { "left" } else { "right" }.into());
    table.insert("bar".into(), (place.bar as i64).into());
    table.insert("open".into(), place.open.into());
    table.insert("folded".into(), place.folded.into());
    if let Some(height) = place.height {
        table.insert("height".into(), f64::from(height.round()).into());
    }
    if let Some(corner) = place.corner {
        table.insert("from-right".into(), corner.right.into());
        table.insert("from-bottom".into(), corner.bottom.into());
        table.insert("x".into(), f64::from(corner.x.round()).into());
        table.insert("y".into(), f64::from(corner.y.round()).into());
    }
    table.into()
}

/// `None` when it does not even say which panel it is. Anything else that is wrong is as if it was not there.
fn read_place(value: &Kind) -> Option<PanelPlace> {
    let is = |name: &str| value.get(name).and_then(Kind::as_bool).unwrap_or(false);
    let number = |name: &str| {
        let value = value.get(name)?;
        let number = value.as_float().or_else(|| value.as_integer().map(|number| number as f64))?;
        (0.0..=MOST).contains(&number).then_some(number as f32)
    };
    let corner = number("x").zip(number("y"));
    Some(PanelPlace {
        name: value.get("name")?.as_str()?.to_owned(),
        side: if value.get("side").and_then(Kind::as_str) == Some("left") { Side::Left } else { Side::Right },
        bar: value.get("bar").and_then(Kind::as_integer).and_then(|bar| usize::try_from(bar).ok()).unwrap_or(0),
        corner: corner.map(|(x, y)| Corner { right: is("from-right"), bottom: is("from-bottom"), x, y }),
        height: number("height"),
        folded: is("folded"),
        open: is("open"),
    })
}

#[cfg(test)]
mod tests;
