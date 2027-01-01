// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

#[test]
fn a_page_of_the_highscores_is_read() {
    let begun = Output::default().u8(0xB1).u8(0).u8(1).text("Nova").text("Nova").u8(2).u8(0).u8(3).u8(255);
    let chosen = begun.u8(2).u32(u32::MAX).text("(all)").u32(1).text("Knight").u32(1).u8(1).u8(8).text("Magic").u8(8);
    let row = chosen.u16(2).u16(5).u8(1).u32(21).text("Ana").text("").u8(11).text("Nova").u16(300).u8(1).u64(9);
    let ana = Ranked {
        rank: 21,
        name: "Ana".into(),
        title: String::new(),
        vocation: 11,
        world: "Nova".into(),
        level: 300,
        is_own: true,
        points: 9,
    };
    let all = Highscores {
        worlds: vec!["Nova".into()],
        world: "Nova".into(),
        kinds: vec![0, 3],
        protection: -1,
        vocations: vec![(-1, "(all)".into()), (1, "Knight".into())],
        vocation: 1,
        categories: vec![(8, "Magic".into())],
        category: 8,
        page: 2,
        pages: 5,
        rows: vec![ana],
        chosen: Some(0),
        has_titles: false,
        measure: Measure::Level,
        made_at: 70,
    };
    assert_eq!(one(row.u8(0).u8(0).u8(0).u32(70)), Message::Highscores(Some(Box::new(all))));
    assert_eq!(one(Output::default().u8(0xB1).u8(1)), Message::Highscores(None));
}
