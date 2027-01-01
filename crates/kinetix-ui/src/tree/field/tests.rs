// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::drawing::first_seen;
use super::*;

fn field(value: &str, anchor: usize, cursor: usize, most: usize) -> Field {
    Field { value: value.into(), anchor, cursor, most, ..Field::default() }
}

#[test]
fn what_is_typed_goes_where_the_cursor_is() {
    assert_eq!(field("ação", 2, 2, 10).replaced("b"), ("acbão".replace('c', "ç"), 3));
    assert_eq!(field("ação", 1, 3, 10).replaced(""), ("ao".into(), 1));
    assert_eq!(field("ação", 3, 1, 10).replaced("xyz"), ("axyzo".into(), 4));
}

#[test]
fn a_field_never_passes_its_limit_and_has_one_line() {
    assert_eq!(field("abc", 3, 3, 5).replaced("defgh"), ("abcde".into(), 5));
    // What is replaced gives its room.
    assert_eq!(field("abcde", 0, 5, 5).replaced("123456789"), ("12345".into(), 5));
    assert_eq!(field("", 0, 0, 9).replaced("a\nb\u{7}\tc"), ("a b c".into(), 5));
    assert_eq!(field("abc", 3, 3, 2).replaced("d"), ("abc".into(), 3));
}

#[test]
fn what_is_seen_of_a_text_follows_the_cursor() {
    // A short text at the right stays there, however many times it is drawn.
    assert_eq!(first_seen(-70.0, 30.0, 30.0, 100.0), 0.0);
    assert_eq!(first_seen(0.0, 130.0, 130.0, 100.0), 30.0);
    assert_eq!(first_seen(30.0, 10.0, 130.0, 100.0), 10.0);
    assert_eq!(first_seen(30.0, 120.0, 120.0, 100.0), 20.0);
}
