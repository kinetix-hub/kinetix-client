// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.x && point.x < self.right() && point.y >= self.y && point.y < self.bottom()
    }

    pub fn intersect(&self, other: &Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Self {
            x,
            y,
            width: (self.right().min(other.right()) - x).max(0.0),
            height: (self.bottom().min(other.bottom()) - y).max(0.0),
        }
    }

    /// The same rectangle in screen pixels. Edges are rounded, not sizes, so neighbours never leave a gap.
    pub fn to_pixels(&self, scale: f32) -> Self {
        let x = (self.x * scale).round();
        let y = (self.y * scale).round();
        Self { x, y, width: (self.right() * scale).round() - x, height: (self.bottom() * scale).round() - y }
    }
}

/// A part of a ring. Its angles are in degrees, from the right side to below.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sector {
    pub inner: f32,
    pub outer: f32,
    pub from: f32,
    pub to: f32,
}

impl Sector {
    /// How far it goes, at most the whole ring.
    pub fn sweep(&self) -> f32 {
        (self.to - self.from).clamp(0.0, 360.0)
    }

    pub fn is_empty(&self) -> bool {
        self.outer <= self.inner.max(0.0) || self.sweep() <= 0.0
    }

    #[must_use]
    pub fn scaled(&self, scale: f32) -> Self {
        Self { inner: self.inner * scale, outer: self.outer * scale, ..*self }
    }

    /// Whether a point is in it, seen from the middle of the ring.
    pub fn contains(&self, at: Point) -> bool {
        let far = at.x.hypot(at.y);
        let angle = (at.y.atan2(at.x).to_degrees() - self.from).rem_euclid(360.0);
        far >= self.inner && far < self.outer && angle < self.sweep()
    }

    /// The least rectangle around it, seen from the middle of the ring.
    pub fn bounds(&self) -> Rect {
        let (inner, sweep) = (self.inner.max(0.0), self.sweep());
        // Its corners, and where it crosses the lines that go right, down, left and up.
        let crossed = (0..4).map(|side| side as f32 * 90.0).filter(|side| (side - self.from).rem_euclid(360.0) < sweep);
        let angles = crossed.chain([self.from, self.from + sweep]);
        let points = angles.flat_map(|angle| {
            let (sin, cos) = angle.to_radians().sin_cos();
            [inner, self.outer].map(|far| (cos * far, sin * far))
        });
        let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in points {
            (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x), bottom.max(y));
        }
        Rect::new(left, top, right - left, bottom - top)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl Color {
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);
    pub const WHITE: Self = Self::rgba(255, 255, 255, 255);
    pub const BLACK: Self = Self::rgba(0, 0, 0, 255);

    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self { red, green, blue, alpha }
    }

    /// Reads a color such as `#f0f000`.
    pub fn read(text: &str) -> Option<Self> {
        // A sign is not a digit, though the reading below would take it.
        let is_color = |digits: &&str| digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
        let digits = text.strip_prefix('#').filter(is_color)?;
        let number = u32::from_str_radix(digits, 16).ok()?;
        let [_, red, green, blue] = number.to_be_bytes();
        Some(Self { red, green, blue, alpha: u8::MAX })
    }

    #[must_use]
    pub fn faded(self, opacity: f32) -> Self {
        let alpha = (f32::from(self.alpha) * opacity.clamp(0.0, 1.0)).round() as u8;
        Self { alpha, ..self }
    }

    pub(crate) fn bytes(self) -> [u8; 4] {
        [self.red, self.green, self.blue, self.alpha]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rounded(area: Rect) -> [i32; 4] {
        [area.x, area.y, area.right(), area.bottom()].map(|side| side.round() as i32)
    }

    #[test]
    fn a_part_of_a_ring_knows_where_it_is() {
        let corner = Sector { inner: 50.0, outer: 100.0, from: 180.0, to: 270.0 };
        assert_eq!(rounded(corner.bounds()), [-100, -100, 0, 0]);
        assert!(corner.contains(Point { x: -53.0, y: -53.0 }));
        assert!(!corner.contains(Point { x: -30.0, y: -30.0 }), "too near");
        assert!(!corner.contains(Point { x: 53.0, y: -53.0 }), "another side");
        // Around the end of the circle.
        let right = Sector { inner: 0.0, outer: 10.0, from: 315.0, to: 405.0 };
        assert_eq!(rounded(right.bounds()), [0, -7, 10, 7]);
        assert!(right.contains(Point { x: 5.0, y: 1.0 }) && right.contains(Point { x: 5.0, y: -1.0 }));
        assert!(!right.contains(Point { x: -5.0, y: 0.0 }));
    }

    #[test]
    fn nothing_and_the_whole_ring() {
        assert!(Sector { inner: 5.0, outer: 5.0, from: 0.0, to: 90.0 }.is_empty());
        assert!(Sector { inner: 0.0, outer: 5.0, from: 90.0, to: 0.0 }.is_empty());
        let ring = Sector { inner: 5.0, outer: 10.0, from: -90.0, to: 900.0 };
        assert_eq!((ring.sweep(), rounded(ring.bounds())), (360.0, [-10, -10, 10, 10]));
    }
}
