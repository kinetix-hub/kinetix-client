// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How the panels of a bar share its height.

/// What a panel asks for.
#[derive(Clone, Copy)]
pub struct Slot {
    pub least: f32,
    pub wanted: f32,
    pub most: f32,
}

/// The height of each panel, or `None` for the ones that have to close. The ones at the bottom shrink first, and only
/// when that is not enough they close, also from the bottom. `keep` is the one all this is for.
pub fn fit(slots: &[Slot], room: f32, keep: Option<usize>) -> Vec<Option<f32>> {
    let mut heights: Vec<_> = slots.iter().map(|slot| Some(slot.wanted.clamp(slot.least, slot.most))).collect();
    let mut over = heights.iter().flatten().sum::<f32>() - room;
    let least: f32 = slots.iter().map(|slot| slot.least).sum();
    let mut lacking = least - room;
    for (number, (height, slot)) in heights.iter_mut().zip(slots).enumerate().rev() {
        if lacking <= 0.5 {
            break;
        }
        if Some(number) != keep {
            lacking -= slot.least;
            over -= height.take().unwrap_or_default();
        }
    }
    for (height, slot) in heights.iter_mut().zip(slots).rev() {
        if let Some(height) = height {
            let cut = over.clamp(0.0, *height - slot.least);
            *height -= cut;
            over -= cut;
        }
    }
    heights
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heights(asked: &[(f32, f32)], room: f32, keep: Option<usize>) -> Vec<i32> {
        let slots: Vec<_> = asked.iter().map(|&(least, wanted)| Slot { least, wanted, most: 300.0 }).collect();
        fit(&slots, room, keep).into_iter().map(|height| height.map_or(0, |height| height as i32)).collect()
    }

    #[test]
    fn the_ones_at_the_bottom_shrink_first_and_only_then_close() {
        let asked = [(50.0, 200.0), (50.0, 200.0), (50.0, 200.0)];
        assert_eq!(heights(&asked, 700.0, None), [200, 200, 200]);
        assert_eq!(heights(&asked, 500.0, None), [200, 200, 100]);
        assert_eq!(heights(&asked, 400.0, None), [200, 150, 50]);
        assert_eq!(heights(&asked, 150.0, None), [50, 50, 50]);
        assert_eq!(heights(&asked, 149.0, None), [99, 50, 0]);
        // The one that asked for the room stays, and what is left over goes back to the others.
        assert_eq!(heights(&asked, 149.0, Some(2)), [99, 0, 50]);
        assert_eq!(heights(&asked, 60.0, Some(2)), [0, 0, 60]);
        // Even alone and without room, it does not close.
        assert_eq!(heights(&asked, 20.0, Some(0)), [50, 0, 0]);
        assert_eq!(heights(&[(50.0, 900.0)], 700.0, None), [300]);
        assert!(heights(&[], 700.0, None).is_empty());
    }
}
