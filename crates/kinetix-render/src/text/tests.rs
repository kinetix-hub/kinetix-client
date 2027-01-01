// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn style(family: &str, size: f32, weight: u16) -> TextStyle {
    TextStyle {
        families: [family.to_owned()].into(),
        size,
        line_height: size + 3.0,
        weight,
        wrap: false,
        ellipsis: false,
        marks: Marks::None,
    }
}

/// The pixels of a letter, without the empty lines around it, and the place of its corner.
fn draw(fonts: &mut Fonts, text: &str, style: &TextStyle) -> Option<(String, i32, i32, f32)> {
    // Twice, to see how far one starts from the other. Some fonts join two letters into one drawing.
    let block = fonts.layout(&text.repeat(2), style, None);
    let advance = block.glyphs.get(1).map_or(0, |second| second.x - block.glyphs[0].x) as f32;
    let slot = fonts.glyph(block.glyphs.first()?.key)?;
    let pixels = fonts.atlas.pending.last()?.pixels.clone();
    let rows: Vec<_> = pixels.chunks(slot.width as usize).collect();
    let full = |row: &[u8]| row.iter().any(|&pixel| pixel > 0);
    let (first, last) = (rows.iter().position(|row| full(row))?, rows.iter().rposition(|row| full(row))?);
    let column = |x: &usize| rows.iter().any(|row| row[*x] > 0);
    let columns = 0..slot.width as usize;
    let (left, right) = (columns.clone().find(column)?, columns.rev().find(column)?);
    let lines = rows[first..=last]
        .iter()
        .map(|row| row[left..=right].iter().map(|&pixel| if pixel > 127 { '#' } else { '.' }).collect::<String>());
    Some((lines.collect::<Vec<_>>().join("/"), slot.left + left as i32, slot.top - first as i32, advance))
}

#[test]
fn a_text_is_as_wide_as_its_letters() {
    // Any font of the computer; only the letters it has matter.
    let mut fonts = Fonts::load(&[]);
    for size in [8.0, 11.0, 17.0] {
        let style = style("Verdana", size, 700);
        let text = "Forgot password and/or email";
        let whole = fonts.layout(text, &style, None);
        for (place, glyph) in text.char_indices().zip(&whole.glyphs).map(|((place, _), glyph)| (place, glyph)) {
            // What comes before a letter ends where it begins, so a cursor can be there.
            let before = fonts.layout(&text[..place], &style, None).width;
            assert!((before - glyph.x as f32).abs() <= 1.0, "{size} {place}: {before} and {}", glyph.x);
        }
        assert!(whole.glyphs.last().is_some_and(|last| whole.width > last.x as f32 + 1.0), "{size}");
    }
}

/// Compares with what Windows draws, from a list made on the computer that runs it.
#[test]
#[ignore = "needs the fonts and the list of a Windows computer"]
fn letters_are_the_ones_of_windows() {
    let list = std::fs::read_to_string(std::env::var("KINETIX_LETTERS").unwrap()).unwrap();
    let mut fonts =
        Fonts::load(&["verdana.ttf", "verdanab.ttf"].map(|name| PathBuf::from("C:/Windows/Fonts").join(name)));
    let mut results: std::collections::BTreeMap<(u16, u16), [u32; 4]> = Default::default();
    for line in list.lines() {
        let words: Vec<_> = line.split(' ').collect();
        let number = |at: usize| words[at].parse::<i32>().unwrap();
        let (size, weight) = (number(0) as u16, number(1) as u16);
        let letter = char::from_u32(number(2) as u32).unwrap();
        let (drawn, left, top, width) =
            draw(&mut fonts, &letter.to_string(), &style("Verdana", size.into(), weight)).unwrap_or_default();
        let [all, shape, place, advance] = results.entry((size, weight)).or_default();
        *all += 1;
        let same = drawn == words[6];
        *shape += u32::from(!same);
        *place += u32::from((left, top) != (number(4), number(5)));
        *advance += u32::from(width != number(3) as f32);
        fonts.forget_glyphs();
    }
    for ((size, weight), [all, shape, place, advance]) in results {
        println!("{size} px {weight}: {all} letters, different: {shape} shapes, {place} places, {advance} widths");
    }
}

/// The font that comes with the client, so these run on any computer.
const FREE: &str = "DejaVu Sans";
const ACCENTS: &str = "ÁÀÂÃÉÊÍÓÔÕÚÜÇáàâãéêíóôõúüç";

#[test]
fn small_text_has_no_gray_borders() {
    let mut fonts = Fonts::load(&[]);
    for size in [11.0, 14.0, 17.0, 22.0] {
        for letter in ACCENTS.chars().chain('!'..='~') {
            assert!(draw(&mut fonts, &letter.to_string(), &style(FREE, size, 700)).is_some(), "{letter} at {size}");
        }
        let gray = |pixel: &&u8| !matches!(pixel, 0 | 255);
        assert_eq!(fonts.atlas.pending.iter().flat_map(|letter| &letter.pixels).filter(gray).count(), 0);
    }
}

#[test]
fn accents_do_not_touch_the_letter() {
    let mut fonts = Fonts::load(&[]);
    for letter in "ÁÀÂÃÉÊÓÔÕÚáàâãéêóôõú".chars() {
        let (drawn, ..) = draw(&mut fonts, &letter.to_string(), &style(FREE, 11.0, 700)).unwrap();
        assert!(drawn.split('/').any(|row| !row.contains('#')), "{letter}: {drawn}");
    }
}

#[test]
fn fitted_letters_stay_inside_the_width() {
    let mut fonts = Fonts::load(&[]);
    let text = "Você não pode usar este item aqui: é necessário ter nível 100 e mágica 80.";
    for width in 40..200 {
        for (wrap, ellipsis) in [(true, false), (false, true)] {
            let style = TextStyle { wrap, ellipsis, ..style(FREE, 11.0, 700) };
            let block = fonts.layout(text, &style, Some(width as f32));
            assert!(block.width <= width as f32, "{} in {width}, wrap {wrap}", block.width);
        }
    }
}

#[test]
fn a_broken_font_draws_nothing() {
    let font = dejavu::sans::regular();
    assert!(Fitting::new(&[], 0, 11.0).is_none());
    let fitting = Fitting::new(font, 0, 11.0).unwrap();
    for length in (0..font.len()).step_by(font.len() / 60) {
        for letter in [0, 36, 105, u16::MAX] {
            let _ = Fitting::new(&font[..length], 0, 11.0);
            let _ = fitting.draw(&font[..length], 0, letter);
            let _ = fitting.widening(&font[..length], 0, letter);
        }
    }
}

#[test]
fn what_is_between_marks_is_known_and_the_marks_take_no_room() {
    let mut fonts = Fonts::load(&[]);
    let plain = style("Verdana", 11.0, 400);
    let marked = TextStyle { marks: Marks::Stars, ..plain.clone() };
    let block = fonts.layout("You lose *30%* less", &marked, None);
    let which: String = block.glyphs.iter().map(|glyph| if glyph.mark.is_some() { '#' } else { '.' }).collect();
    assert_eq!(which, ".........###.....");
    assert_eq!(block.width, fonts.layout("You lose 30% less", &plain, None).width);
    // One without an end goes on until there is no more text.
    assert_eq!(fonts.layout("a*b", &marked, None).glyphs.iter().filter(|glyph| glyph.mark.is_some()).count(), 1);
    assert!(fonts.layout("a*b*", &plain, None).glyphs.iter().all(|glyph| !glyph.mark.is_some()));
}

#[test]
fn each_letter_of_a_written_text_has_its_place() {
    let mut fonts = Fonts::load(&[]);
    let plain = style("Verdana", 11.0, 400);
    let wrapped = TextStyle { wrap: true, ..plain.clone() };
    let high = wrapped.line_height;
    // Nothing written is still one line.
    let (block, places) = fonts.layout_written("", &wrapped, Some(100.0));
    assert_eq!((block.height, places), (high, vec![Point::default()]));

    let (block, places) = fonts.layout_written("aé\n\nb\n", &wrapped, Some(100.0));
    let lines: Vec<_> = places.iter().map(|place| (place.y / high) as i32).collect();
    assert_eq!((lines, block.height), (vec![0, 0, 0, 1, 2, 2, 3], high * 4.0));
    assert!(places[1].x > 0.0 && places[2].x > places[1].x);
    assert_eq!([places[3].x, places[4].x, places[6].x], [0.0; 3]);

    // A line that was broken begins at the left, and no letter passes the limit.
    let text = "word word word";
    let limit = fonts.layout("word word", &plain, None).width + 2.0;
    let (_, places) = fonts.layout_written(text, &wrapped, Some(limit));
    assert_eq!(places.len(), text.len() + 1);
    assert_eq!(places[10], Point { x: 0.0, y: high });
    assert!(places[..10].iter().all(|place| place.y == 0.0));
    // In one line, they are where a text that ends there would end.
    let (_, places) = fonts.layout_written(text, &plain, None);
    for (at, place) in places.iter().enumerate() {
        assert!((place.x - fonts.layout(&text[..at], &plain, None).width).abs() <= 1.0, "{at}");
    }
}
