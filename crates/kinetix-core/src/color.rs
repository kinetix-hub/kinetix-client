// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

/// Colors an outfit can have.
pub const OUTFIT_COLORS: usize = HUES * TONES.len();

/// The first of each line is a grey, the others go around the circle of colors.
const HUES: usize = 19;
/// How strong and how bright the colors of each line are.
const TONES: [(f32, f32); 7] =
    [(0.25, 1.0), (0.25, 0.75), (0.5, 0.75), (0.667, 0.75), (1.0, 1.0), (1.0, 0.75), (1.0, 0.5)];

/// A color of an outfit, by the number the server sends: red, green and blue. The unknown ones are like the first.
pub fn outfit_color(number: u8) -> [u8; 3] {
    let number = if usize::from(number) < OUTFIT_COLORS { usize::from(number) } else { 0 };
    let (column, line) = (number % HUES, number / HUES);
    let Some(&(strength, bright)) = TONES.get(line) else { return [255; 3] };
    let (strength, bright) =
        if column == 0 { (0.0, 1.0 - line as f32 / TONES.len() as f32) } else { (strength, bright) };
    let around = column as f32 / (HUES - 1) as f32 * 6.0;
    // Each channel is full near its own color and fades to both sides of it.
    [0.0, 2.0, 4.0].map(|peak| {
        let far = (around - peak).abs();
        let far = far.min(6.0 - far);
        let faded = 1.0 - (2.0 - far).clamp(0.0, 1.0);
        ((bright * (1.0 - strength * faded)) * 255.0) as u8
    })
}

/// A color of light: six steps of red, green and blue. The unknown ones give no light.
pub fn light_color(number: u8) -> [u8; 3] {
    if number > 215 {
        return [0; 3];
    }
    [number / 36, number / 6 % 6, number % 6].map(|step| step * 51)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outfit_colors_are_the_known_ones() {
        assert_eq!(OUTFIT_COLORS, 133);
        assert_eq!([0, 114, 94, 132, 200].map(outfit_color), [[255; 3], [36; 3], [255, 0, 0], [127, 0, 0], [255; 3]]);
        // A third and two thirds of the circle.
        assert_eq!([82, 88].map(outfit_color), [[0, 255, 0], [0, 0, 255]]);
    }

    #[test]
    fn light_has_six_steps_of_each_color() {
        assert_eq!([215, 180, 5, 0, 216].map(light_color), [[255; 3], [255, 0, 0], [0, 0, 255], [0; 3], [0; 3]]);
    }
}
