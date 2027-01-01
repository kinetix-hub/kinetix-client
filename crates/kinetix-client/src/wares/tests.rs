// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

/// Objects with what the files say about each one after the picture.
pub(crate) fn files(all: &[(u8, &str, &[u8])]) -> Appearances {
    let inside = |id: u8, name: &str, flags: &[u8]| {
        let picture = [0x12, 4, 0x1A, 2, 40, 1];
        let name = [&[0x22, name.len() as u8], name.as_bytes()].concat();
        [&[8, id][..], &picture, &[0x1A, flags.len() as u8], flags, &name].concat()
    };
    let objects = all.iter().map(|(id, name, flags)| {
        let inside = inside(*id, name, flags);
        [vec![0x0A, inside.len() as u8], inside].concat()
    });
    Appearances::read(&objects.collect::<Vec<_>>().concat()).unwrap()
}

/// Of a kind of the market, which starts the others.
pub(crate) fn market(kind: u8, more: &[u8]) -> Vec<u8> {
    [&[0xA2, 2, 4, 8, kind, 16, 9], more].concat()
}

#[test]
fn each_choice_leaves_some_out() {
    // For knights of level 55, with both hands and the second class. Bought by Al for 9.
    let great = market(20, &[0x92, 2, 2, 8, 0, 0x82, 3, 2, 8, 2, 0xF0, 3, 1, 0xF8, 3, 55]);
    let gem = market(15, &[0xC2, 2, 6, 10, 2, b'A', b'l', 32, 9]);
    let files =
        files(&[(1, "Giant Sword", &great), (2, "sword", &market(20, &[])), (3, "gem", &gem), (4, "wall", &[])]);
    let every = || Filter { kind: ALL.into(), ..Filter::default() };
    let seen = |filter: Filter| (1..=4).filter(|id| filter.allows(*id, &files)).collect::<Vec<u16>>();
    assert!(seen(Filter::default()).is_empty());
    assert_eq!(seen(every()), [1, 2, 3, 4]);
    for (kind, ids) in [("swords", &[1, 2][..]), ("weapons", &[1, 2]), ("valuables", &[3]), ("unassigned", &[4])] {
        assert_eq!(seen(Filter { kind: kind.into(), ..every() }), ids, "{kind}");
    }
    assert_eq!(seen(Filter { search: "sword".into(), ..every() }), [1, 2]);
    assert_eq!(seen(Filter { buyer: "Al".into(), ..every() }), [3]);
    assert_eq!(seen(Filter { level: Some(54), ..every() }), [2, 3, 4]);
    assert_eq!(seen(Filter { level: Some(55), ..every() }), [1, 2, 3, 4]);
    assert_eq!(seen(Filter { vocation: Some(vocation(13)), ..every() }), [2, 3, 4]);
    assert_eq!(seen(Filter { vocation: Some(vocation(11)), ..every() }), [1, 2, 3, 4]);
    assert_eq!(seen(Filter { one_handed: true, ..every() }), [2]);
    assert_eq!(seen(Filter { two_handed: true, ..every() }), [1]);
    assert_eq!(seen(Filter { class: Some(2), ..every() }), [1]);
}

#[test]
fn large_amounts_fit_in_their_place() {
    assert_eq!(
        [0, 9_999, 10_000, 999_999, 1_000_000, u32::MAX].map(short),
        ["0", "9999", "10k", "999k", "1kk", "4294kk"]
    );
}
