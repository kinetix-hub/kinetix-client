// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bar with the floors of a house: the ones that it does not have are gray.

use std::ops::RangeInclusive;

use kinetix_core::{FLOORS, GROUND_FLOOR};

type Color = [f32; 4];

pub const SIZE: (u32, u32) = (14, 67);
/// Each floor is this far under the one over it.
const BETWEEN: usize = 4;
/// The edge, the inside, the light and the shadow of a floor.
const SHAPE: [&[u8; 14]; 8] = [
    b"      bb      ",
    b"    bbffbb    ",
    b"  bbffffffbb  ",
    b"bbhhffffffffbb",
    b"  bbhhffffbb  ",
    b"    bbhhbb    ",
    b"    ssbbss    ",
    b"     ssss     ",
];

/// The edge and the inside of a floor, and how much darker it is.
fn colors(floor: u8, has: bool) -> (Color, Color, f32) {
    let solid = |[red, green, blue]: [u8; 3], alpha: u8| [red, green, blue, alpha].map(f32::from);
    let (edge, inside, darker) = match floor {
        _ if !has => return (solid([0x41; 3], 0xAA), solid([0x93; 3], 0xAA), 1.0 + f32::from(floor) * 0.1),
        0..GROUND_FLOOR => ([0x2E, 0x49, 0x55], [0x64, 0xA8, 0xC3], floor),
        GROUND_FLOOR => ([0x30, 0x3B, 0x20], [0x70, 0x8C, 0x44], 0),
        _ => ([0x3B, 0x28, 0x20], [0x8C, 0x59, 0x44], floor - GROUND_FLOOR - 1),
    };
    (solid(edge, 255), solid(inside, 255), 1.0 + f32::from(darker) * 0.1)
}

/// More than 1 makes it lighter. What does not fit in the largest part of the color takes away from how strong it is.
fn lit([red, green, blue, alpha]: Color, by: f32) -> Color {
    let (most, least) = (red.max(green).max(blue), red.min(green).min(blue));
    let value = most * by;
    let strength = if most > 0.0 { (most - least) / most } else { 0.0 };
    let left = (strength - (value - 255.0).max(0.0) / 255.0).max(0.0);
    let value = value.min(255.0);
    let part = |color: f32| {
        let share = if most > least { (most - color) / (most - least) } else { 0.0 };
        value * (1.0 - left * share)
    };
    [part(red), part(green), part(blue), alpha]
}

pub fn picture(chosen: u8, of_house: &RangeInclusive<u8>) -> Vec<u8> {
    let mut pixels = vec![[0.0_f32; 4]; (SIZE.0 * SIZE.1) as usize];
    // The lowest first, so that the ones over it cover it.
    for floor in (0..FLOORS).rev() {
        let has = of_house.contains(&floor);
        let (edge, inside, darker) = colors(floor, has);
        let (edge, inside) = (lit(edge, 1.0 / darker), lit(inside, 1.0 / darker));
        let light = if has && floor == chosen { [2.5, 2.0, 3.0] } else { [1.0, 1.0, 1.5] };
        for (line, row) in SHAPE.iter().enumerate() {
            let start = (usize::from(floor) * BETWEEN + line) * row.len();
            let own = pixels.get_mut(start..start + row.len()).unwrap_or_default();
            for (pixel, part) in own.iter_mut().zip(*row) {
                let over = match part {
                    b'b' => lit(edge, light[0]),
                    b'f' => lit(inside, light[1]),
                    b'h' => lit(inside, light[2]),
                    b's' if floor < FLOORS - 1 => [edge[0], edge[1], edge[2], edge[3] / 2.0],
                    _ => continue,
                };
                let (share, under) = (over[3] / 255.0, pixel[3] / 255.0);
                let whole = share + under * (1.0 - share);
                let mix = |over: f32, below: f32| (over * share + below * under * (1.0 - share)) / whole;
                *pixel = [mix(over[0], pixel[0]), mix(over[1], pixel[1]), mix(over[2], pixel[2]), whole * 255.0];
            }
        }
    }
    pixels.into_iter().flatten().map(|color| color.round() as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floor_that_the_house_does_not_have_is_gray() {
        let pixels = picture(7, &(6..=7));
        assert_eq!(pixels.len() as u32, SIZE.0 * SIZE.1 * 4);
        // The middle of the left side of each floor, where nothing covers it.
        let at = |floor: usize| {
            let start = ((floor * BETWEEN + 3) * 14 + 4) * 4;
            <[u8; 4]>::try_from(&pixels[start..start + 4]).unwrap()
        };
        let is_gray = |[red, green, blue, _]: [u8; 4]| red == green && green == blue;
        assert!(is_gray(at(5)) && is_gray(at(8)) && !is_gray(at(6)) && !is_gray(at(7)));
        assert_eq!(at(6), [62, 105, 122, 255], "the color over 1.6");
        assert_eq!(at(7), [214, 255, 149, 255], "twice as light, which takes from its color");
    }
}
