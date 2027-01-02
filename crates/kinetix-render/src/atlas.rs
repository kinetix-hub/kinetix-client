// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Packs small pictures into one texture. Only its edge is kept: how far down it is used, from side to side. Each picture goes
//! where it ends high and leaves little empty below it.

use crate::images::Region;

/// A piece of the edge, from `left` to where the next one begins.
#[derive(Clone, Copy)]
struct Step {
    left: u32,
    width: u32,
    bottom: u32,
}

pub struct Upload {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub struct Atlas {
    width: u32,
    height: u32,
    edge: Vec<Step>,
    pub pending: Vec<Upload>,
}

impl Atlas {
    pub fn new((width, height): (u32, u32)) -> Self {
        Self { width, height, edge: vec![Step { left: 0, width, bottom: 0 }], pending: Vec::new() }
    }

    /// How far down it is used.
    pub fn used(&self) -> u32 {
        self.edge.iter().map(|step| step.bottom).max().unwrap_or(0)
    }

    pub fn clear(&mut self) {
        self.edge = vec![Step { left: 0, width: self.width, bottom: 0 }];
        self.pending.clear();
    }

    /// The place of the picture, or `None` when it does not fit.
    pub fn insert(&mut self, width: u32, height: u32, pixels: Vec<u8>) -> Option<(u32, u32)> {
        let place = self.reserve(width, height)?;
        self.pending.push(Upload { x: place.0, y: place.1, width, height, pixels });
        Some(place)
    }

    /// Other pixels in a place that was reserved. What was going to be there is forgotten, so that nothing piles up while
    /// nothing is drawn.
    pub fn replace(&mut self, place: Region, pixels: Vec<u8>) {
        let Region { x, y, width, height } = place;
        self.pending.retain(|other| (other.x, other.y) != (x, y));
        self.pending.push(Upload { x, y, width, height, pixels });
    }

    pub fn reserve(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        let (left, top) = (0..self.edge.len())
            .filter_map(|first| self.top_at(first, width))
            .filter(|(_, top, _)| top + height <= self.height)
            .min_by_key(|(left, top, empty)| (top * width + empty, *left))
            .map(|(left, top, _)| (left, top))?;
        self.cover(Step { left, width, bottom: top + height });
        Some((left, top))
    }

    /// Where something this wide would be with its left side at the beginning of a step, and how much would stay empty
    /// below it.
    fn top_at(&self, first: usize, width: u32) -> Option<(u32, u32, u32)> {
        let steps = self.edge.get(first..)?;
        let left = steps.first()?.left;
        let end = left.checked_add(width).filter(|end| *end <= self.width)?;
        let below = || steps.iter().take_while(|step| step.left < end);
        let top = below().map(|step| step.bottom).max()?;
        let empty = below().map(|step| (top - step.bottom) * (step.width.min(end - step.left))).sum();
        Some((left, top, empty))
    }

    /// What is below the picture is no longer on the edge.
    fn cover(&mut self, picture: Step) {
        let end = picture.left + picture.width;
        let mut edge = Vec::with_capacity(self.edge.len() + 1);
        for step in &self.edge {
            let step_end = step.left + step.width;
            if step.left == picture.left {
                edge.push(picture);
            }
            if step.left < picture.left || step.left >= end {
                edge.push(*step);
            } else if step_end > end {
                edge.push(Step { left: end, width: step_end - end, ..*step });
            }
        }
        edge.dedup_by(|step, before| {
            let is_level = step.bottom == before.bottom;
            if is_level {
                before.width += step.width;
            }
            is_level
        });
        self.edge = edge;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_never_overlap_and_a_full_atlas_says_so() {
        let mut atlas = Atlas::new((64, 64));
        let mut places = Vec::new();
        while let Some(place) = atlas.insert(10, 7 + places.len() as u32 % 3, Vec::new()) {
            places.push((place, 7 + places.len() as u32 % 3));
        }
        assert!(places.len() >= 30, "{}", places.len());
        for (index, ((x, y), height)) in places.iter().enumerate() {
            assert!(x + 10 <= 64 && y + height <= 64);
            for ((other_x, other_y), other_height) in &places[..index] {
                let apart =
                    x + 10 <= *other_x || other_x + 10 <= *x || y + height <= *other_y || other_y + other_height <= *y;
                assert!(apart);
            }
        }
    }

    #[test]
    fn low_pictures_fill_the_place_beside_a_high_one() {
        let mut atlas = Atlas::new((30, 40));
        assert_eq!(atlas.reserve(10, 40), Some((0, 0)));
        for row in 0..8 {
            assert_eq!(atlas.reserve(10, 5), Some((10, row * 5)));
            assert_eq!(atlas.reserve(10, 5), Some((20, row * 5)));
        }
        assert_eq!((atlas.reserve(1, 1), atlas.reserve(31, 1)), (None, None));
        atlas.clear();
        assert_eq!(atlas.reserve(30, 40), Some((0, 0)));
    }
}
