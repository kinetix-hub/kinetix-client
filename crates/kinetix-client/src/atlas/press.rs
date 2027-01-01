// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A map that goes with the pointer while the button is down.

use kinetix_render::Point;

/// How far the pointer goes before the map goes with it, in interface pixels.
const DRAGGED: f32 = 3.0;

pub struct Press {
    last: Point,
    from: Point,
    pub is_drag: bool,
}

impl Press {
    pub fn new(at: Point) -> Self {
        Self { last: at, from: at, is_drag: false }
    }

    /// The pixels that the map goes to the right and down.
    pub fn moved(&mut self, at: Point, scale: f32) -> Option<(f64, f64)> {
        let far = DRAGGED * scale;
        self.is_drag |= (at.x - self.from.x).abs() > far || (at.y - self.from.y).abs() > far;
        let moved = |last: f32, at: f32| f64::from((last - at) / scale);
        let by = (moved(self.last.x, at.x), moved(self.last.y, at.y));
        self.is_drag.then(|| {
            self.last = at;
            by
        })
    }
}
