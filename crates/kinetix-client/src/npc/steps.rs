// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The slider that chooses how many: the first half of it goes one by one, and the other faster and faster, as the one
//! of the official client.

/// Places of the slider, from none to this.
pub const PLACES: f64 = 1_000.0;
/// The amount in the middle of the slider.
const PLAIN: f64 = 50.0;
/// The amount at three quarters of it, for each one of the largest.
const HALFWAY: f64 = 0.1;
/// From more than so many on, the amounts go by so many.
const STEPS: [(u32, u32); 5] = [(2_000, 1_000), (500, 100), (200, 25), (100, 10), (50, 5)];

fn step(amount: u32) -> u32 {
    STEPS.iter().find(|(above, _)| amount > *above).map_or(1, |(_, step)| *step)
}

fn rounded(amount: u32) -> u32 {
    let step = step(amount);
    (amount + step / 2) / step * step
}

/// How the second half grows, when there is a lot: `a + b * exp(c * share)`.
fn curve(most: f64) -> Option<(f64, f64, f64)> {
    let middle = most * HALFWAY;
    if middle <= 2.0 * PLAIN {
        return None;
    }
    let spread = PLAIN - 2.0 * middle + most;
    let a = (PLAIN * most - middle * middle) / spread;
    let b = (middle - PLAIN) * (middle - PLAIN) / spread;
    Some((a, b, 2.0 * ((most - middle) / (middle - PLAIN)).ln()))
}

/// The amount at a place of the slider.
pub fn amount_at(place: f64, most: u32) -> u32 {
    let (share, least) = ((place / PLACES).clamp(0.0, 1.0), 1.0_f64.min(most.into()));
    if share >= 1.0 {
        return most;
    }
    let whole = f64::from(most);
    let amount = if whole <= 2.0 * PLAIN {
        least + share * (whole - least)
    } else if share < 0.5 {
        least + (PLAIN - least) * share * 2.0
    } else {
        let share = (share - 0.5) * 2.0;
        curve(whole).map_or(PLAIN + (whole - PLAIN) * share, |(a, b, c)| a + b * (c * share).exp())
    };
    let amount = amount.round() as u32;
    if share > 0.0 { rounded(amount).min(most) } else { amount }
}

/// Where the slider is for an amount.
pub fn place_of(amount: u32, most: u32) -> f64 {
    if most <= 1 {
        return 0.0;
    }
    let (amount, whole) = (f64::from(amount), f64::from(most));
    let share = if whole <= 2.0 * PLAIN {
        (amount - 1.0) / (whole - 1.0)
    } else if amount < PLAIN {
        (amount - 1.0) / (PLAIN - 1.0) / 2.0
    } else {
        let share = curve(whole).map_or((amount - PLAIN) / (whole - PLAIN), |(a, b, c)| ((amount - a) / b).ln() / c);
        0.5 + share / 2.0
    };
    (share.clamp(0.0, 1.0) * PLACES).round()
}

/// The next amount that the buttons at the ends give.
pub fn stepped(amount: u32, most: u32, is_more: bool) -> u32 {
    let next = if is_more {
        rounded(amount + step(amount + 1))
    } else {
        let edge = STEPS.iter().map(|(above, _)| *above).find(|above| amount > *above).unwrap_or(1);
        let less = amount.saturating_sub(step(amount));
        // It stops where the steps change.
        if less < edge { edge } else { rounded(less) }
    };
    next.clamp(1.min(most), most)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slider_goes_from_one_to_the_most() {
        for most in [1, 2, 60, 100, 101, 900, 1_500, 10_000] {
            assert_eq!((amount_at(0.0, most), amount_at(PLACES, most)), (1, most), "{most}");
            let amounts: Vec<_> = (0..=1_000).map(|place| amount_at(place.into(), most)).collect();
            assert!(amounts.is_sorted() && amounts.iter().all(|amount| (1..=most).contains(amount)), "{most}");
        }
        assert_eq!((amount_at(0.0, 0), amount_at(PLACES, 0), place_of(0, 0)), (0, 0, 0.0));
        assert_eq!((amount_at(500.0, 10_000), amount_at(750.0, 10_000)), (50, 1_000));
        assert_eq!(amount_at(600.0, 10_000) % 5, 0);
    }

    #[test]
    fn an_amount_has_its_place() {
        for most in [2, 100, 900, 10_000] {
            for amount in [1, 2, 50, 100, 500, 1_000, 10_000].into_iter().filter(|amount| *amount <= most) {
                let seen = amount_at(place_of(amount, most), most);
                assert!(seen.abs_diff(amount) <= step(amount), "{seen} for {amount} of {most}");
            }
        }
    }

    #[test]
    fn the_buttons_stop_where_the_steps_change() {
        let up = |amount| stepped(amount, 10_000, true);
        assert_eq!([1, 49, 50, 55, 100, 500, 2_000, 10_000].map(up), [2, 50, 55, 60, 110, 600, 3_000, 10_000]);
        let down = |amount| stepped(amount, 10_000, false);
        assert_eq!([3_000, 2_000, 110, 55, 50, 2, 1].map(down), [2_000, 1_900, 100, 50, 49, 1, 1]);
        assert_eq!((stepped(0, 0, true), stepped(9, 9, true)), (0, 9));
    }
}
