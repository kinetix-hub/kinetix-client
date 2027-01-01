// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

#[test]
fn a_paper_says_what_is_written_and_by_whom() {
    let out =
        Output::default().u8(0x96).u32(7).u16(100).u16(1999).text("Dear\nBob").text("Ana").u8(1).text("2026-12-31");
    let item = Item { id: 100, ..Item::default() };
    let paper = Paper {
        number: 7,
        item,
        most: 1999,
        text: "Dear\nBob".into(),
        writer: "Ana".into(),
        was_traded: true,
        date: "2026-12-31".into(),
    };
    assert_eq!(one(out), Message::Paper(Box::new(paper)));
}

#[test]
fn a_list_of_names_goes_back_with_its_numbers() {
    let out = Output::default().u8(0x97).u8(2).u32(9).text("Ana\nBob");
    assert_eq!(one(out), Message::NameList { kind: 2, number: 9, text: "Ana\nBob".into() });
}

#[test]
fn the_message_of_the_guild_is_only_a_text() {
    assert_eq!(one(Output::default().u8(0xAE).text("Meet at noon")), Message::GuildMessage("Meet at noon".into()));
}

#[test]
fn a_thing_is_told_with_everything_that_is_known_of_it() {
    let thing = |out: Output| out.text("plate armor").u16(101).u8(3).u8(2).u16(7).u16(0);
    let about = |out: Output| out.u8(2).text("Armor").text("10").text("Weight").text("120.00 oz");
    let package = about(thing(Output::default().u8(0x76).u8(0).u8(1).u32(9).u8(1)));
    let seen = Seen {
        name: "plate armor".into(),
        item: Item { id: 101, amount: 3, ..Item::default() },
        about: vec![("Armor".into(), "10".into()), ("Weight".into(), "120.00 oz".into())],
    };
    assert_eq!(one(package), Message::Closer { in_cyclopedia: true, things: vec![seen] });
    // A player, with a thing and the looks, is for later.
    let worn = about(thing(Output::default().u8(0x76).u8(1).u8(0).u32(9).u8(1).u8(4)));
    assert_eq!(one(worn.text("Ana").u16(0).u16(0).u8(0)), Message::Later(0x76));
}
