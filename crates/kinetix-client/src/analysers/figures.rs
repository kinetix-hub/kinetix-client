// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the graphs and the gauges of the windows show.

use kinetix_ui::Value;

/// Lines from the left to the right side.
const COLUMNS: usize = 5;
/// How far from the target the gauge reaches, as a part of it.
const REACH: f64 = 0.5;

/// The top of a graph. It only moves when the line leaves it, or becomes much smaller than it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Top(f64);

impl Top {
    fn fit(&mut self, greatest: f64) -> f64 {
        if self.0 < greatest || greatest * 1.4 < self.0 || self.0 < 1.0 {
            self.0 = (greatest * 1.2).max(1.0).ceil();
        }
        self.0
    }
}

/// A line of what there was in the last minutes, from the oldest.
pub fn graph(line: &[f64], top: &mut Top, minutes: f64, rows: usize) -> Value {
    let top = top.fit(line.iter().copied().fold(0.0, f64::max));
    // From the greatest, which is above, and from the oldest, which is to the left.
    let parts = |count: usize| (0..count).map(move |place| place as f64 / (count - 1).max(1) as f64);
    let row = |part: f64| {
        // ASSUMED(15.40): the lowest one is a plain zero, or it would touch the one above it.
        let (text, place) = if part < 1.0 { (short(top * (1.0 - part)), "above") } else { ("0".to_owned(), "lowest") };
        Value::map([("text", text.into()), ("place", place.into())])
    };
    let rows = parts(rows).map(row).collect();
    // ASSUMED(15.40): without the digit after the point, with which they would be over each other.
    let columns =
        parts(COLUMNS).map(|part| format!("{:.0}", minutes * (part - 1.0)).replace("-0", "0").into()).collect();
    Value::map([
        ("points", Value::List(line.iter().map(|number| Value::Number(number / top)).collect())),
        ("rows", Value::List(rows)),
        ("columns", Value::List(columns)),
    ])
}

/// How far a number is from the one that the player wants.
pub fn gauge(current: f64, target: f64) -> Value {
    let part = ((current - target) / (target * REACH).max(0.01)).clamp(-1.0, 1.0);
    // Where the arrow is, from 0 to 100.
    Value::map([("at", (50.0 + 50.0 * part).into()), ("current", current.into()), ("target", target.into())])
}

/// As short as in the graphs of the official client.
fn short(number: f64) -> String {
    let size = number.abs();
    let (divided, unit) = match size {
        _ if size < 1e3 => (number, ""),
        _ if size < 1e6 => (number / 1e3, "k"),
        _ if size < 1e9 => (number / 1e6, "kk"),
        _ => (number / 1e9, "kkk"),
    };
    // Zero has no sign.
    let divided = if divided == 0.0 { 0.0 } else { divided };
    if divided.abs() < 100.0 { format!("{divided:.1}{unit}") } else { format!("{divided:.0}{unit}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_beside_the_graph_are_short() {
        let numbers = [0.0, -0.0, -60.0, 99.94, 100.0, 1500.0, 250_000.0, 3_400_000.0, 7.0e9];
        assert_eq!(numbers.map(short), ["0.0", "0.0", "-60.0", "99.9", "100", "1.5k", "250k", "3.4kk", "7.0kkk"]);
    }

    #[test]
    fn the_top_only_moves_when_it_has_to() {
        let mut top = Top::default();
        assert_eq!(top.fit(0.0), 1.0);
        assert_eq!(top.fit(100.0), 120.0);
        assert_eq!(top.fit(119.0), 120.0);
        assert_eq!(top.fit(90.0), 120.0);
        assert_eq!(top.fit(80.0), 96.0);
        let Value::Map(shown) = graph(&[0.0, 48.0, 96.0], &mut top, 4.0, 3) else { panic!() };
        assert_eq!(shown["points"], Value::List(vec![0.0.into(), 0.5.into(), 1.0.into()]));
        let row = |text: &str, place: &str| Value::map([("text", text.into()), ("place", place.into())]);
        let rows = vec![row("96.0", "above"), row("48.0", "above"), row("0", "lowest")];
        assert_eq!(shown["rows"], Value::List(rows));
        assert_eq!(shown["columns"], Value::List(["-4", "-3", "-2", "-1", "0"].map(Value::from).into()));
    }

    #[test]
    fn the_gauge_stops_at_its_ends() {
        let at = |current, target| match gauge(current, target) {
            Value::Map(shown) => shown["at"].number().unwrap(),
            _ => panic!(),
        };
        assert_eq!([at(100.0, 100.0), at(125.0, 100.0), at(900.0, 100.0), at(0.0, 100.0)], [50.0, 75.0, 100.0, 0.0]);
        assert_eq!([at(0.0, 0.0), at(5.0, 0.0)], [50.0, 100.0]);
    }
}
