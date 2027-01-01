// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_render::Marks;

use super::*;

fn style() -> TextStyle {
    TextStyle {
        families: [].into(),
        size: 11.0,
        line_height: 13.0,
        weight: 400,
        wrap: true,
        ellipsis: false,
        marks: Marks::None,
    }
}

fn list(lines: &[(u32, &str)]) -> Vec<Value> {
    let line = |&(number, text): &(u32, &str)| {
        let parts = [("number", Value::Number(number.into())), ("text", Value::Text(text.into()))];
        Value::Map(parts.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
    };
    lines.iter().map(line).collect()
}

fn numbers(log: &Log) -> Vec<f64> {
    log.lines.iter().map(|line| line.number).collect()
}

#[test]
fn only_what_is_new_is_measured() {
    let (mut log, mut fonts, variables) = (Log::default(), Fonts::load(&[]), Variables::new());
    log.follow(&list(&[(1, "a"), (2, "b")]), &variables);
    assert!(std::mem::take(&mut log.is_new));
    log.measure(300.0, &style(), 10.0, &mut fonts);
    assert_eq!(log.height, 26.0);

    log.follow(&list(&[(2, "b"), (4, "c")]), &variables);
    assert_eq!((numbers(&log), log.gone, log.is_new), (vec![2.0, 4.0], 13.0, false));
    assert!(log.lines[0].height.is_some() && log.lines[1].height.is_none());

    // The same numbers in another language, and another list.
    log.follow(&list(&[(2, "x"), (4, "c")]), &variables);
    assert!(log.lines.iter().all(|line| line.height.is_none()) && std::mem::take(&mut log.is_new));
    log.follow(&list(&[(1, "a"), (3, "b")]), &variables);
    assert_eq!((numbers(&log), log.is_new), (vec![1.0, 3.0], true));
    log.follow(&[], &variables);
    assert!(log.lines.is_empty());
}

#[test]
fn a_long_line_is_broken_with_the_rest_further() {
    let mut fonts = Fonts::load(&[]);
    let text = "12:00 Ana [8]: a rather long line that does not fit in the room there is";
    let whole = fonts.layout_hanging(text, &[], &style(), 2_000.0, 10.0);
    let broken = fonts.layout_hanging(text, &[], &style(), 200.0, 10.0);
    assert_eq!(whole.height, 13.0);
    assert!(broken.height >= 39.0 && broken.width <= 200.0, "{} {}", broken.height, broken.width);
    assert_eq!(fonts.layout_hanging("a\nb", &[], &style(), 200.0, 10.0).height, 26.0);
}

#[test]
fn what_is_in_braces_is_a_word_to_press() {
    assert_eq!(apart("ask for a {trade} or {job}"), ("ask for a trade or job".into(), vec![10..15, 19..22]));
    // What does not close is only text.
    assert_eq!(apart("a {b").1, []);
    assert_eq!(apart("a } b {} c").1.iter().filter(|mark| !mark.is_empty()).count(), 0);
}
