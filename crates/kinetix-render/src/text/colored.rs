// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::ops::Range;

use crate::geometry::Color;

/// A text with words that say their own color: `a {#f0f000|sword}` is `a sword`, with a yellow one. What is between the
/// marks and has no color stays as it is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Colored {
    pub text: String,
    /// Where each part is, in bytes of the text.
    pub places: Vec<Range<usize>>,
    pub colors: Vec<Color>,
}

impl Colored {
    pub fn read(told: &str) -> Self {
        let (mut all, mut rest) = (Self::default(), told);
        while let Some((before, inside)) = rest.split_once('{') {
            all.text.push_str(before);
            let part = inside.split_once('}').and_then(|(part, after)| {
                let (color, words) = part.split_once('|')?;
                Some((color_of(color)?, words, after))
            });
            let Some((color, words, after)) = part else {
                all.text.push('{');
                rest = inside;
                continue;
            };
            let start = all.text.len();
            all.text.push_str(words);
            all.places.push(start..all.text.len());
            all.colors.push(color);
            rest = after;
        }
        all.text.push_str(rest);
        all
    }
}

fn color_of(text: &str) -> Option<Color> {
    // A sign is not a digit, though the reading below would take it.
    let is_color = |digits: &&str| digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
    let digits = text.strip_prefix('#').filter(is_color)?;
    let number = u32::from_str_radix(digits, 16).ok()?;
    let [_, red, green, blue] = number.to_be_bytes();
    Some(Color { red, green, blue, alpha: u8::MAX })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_say_their_color_and_the_rest_stays() {
        let read = Colored::read("Loot: {#20A0FF|a sword}, {#aaaaaa|meat}.");
        assert_eq!(read.text, "Loot: a sword, meat.");
        assert_eq!(read.places, [6..13, 15..19]);
        assert_eq!(read.colors.first().map(|color| (color.red, color.green, color.blue)), Some((32, 160, 255)));
        for text in ["{", "a {b} c", "{#12|y}", "{#zzzzzz|y}", "{#+12345|y}", "{#aaaaaa|", "}{", ""] {
            let read = Colored::read(text);
            assert_eq!((read.text.as_str(), read.places.len()), (text, 0));
        }
    }
}
