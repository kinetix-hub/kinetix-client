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
        imbuements: vec![7, 0],
        about: vec![("Armor".into(), "10".into()), ("Weight".into(), "120.00 oz".into())],
    };
    assert_eq!(one(package), Message::Closer { window: CloserWindow::Cyclopedia, things: vec![seen] });
}

#[test]
fn a_player_is_told_with_all_that_it_wears() {
    let out = Output::default().u8(0x76).u8(1).u8(0).u32(9).u8(1).u8(4);
    let out = out.text("plate armor").u16(100).u8(0).u8(1).text("Armor").text("10");
    let out = out.text("Ana").u16(128).bytes(&[1, 2, 3, 4, 3]).u8(1).text("Level").text("8");
    let Message::CloserPlayer { player: 9, worn } = one(out) else { panic!() };
    assert_eq!((worn.name.as_str(), worn.outfit.look, worn.outfit.addons), ("Ana", 128, 3));
    assert_eq!(worn.things.iter().map(|one| (one.slot, one.thing.item.id)).collect::<Vec<_>>(), [(4, 100)]);
    assert_eq!(worn.about, [("Level".to_owned(), "8".to_owned())]);
}

#[test]
fn players_say_who_may_look_at_whom() {
    let closeness = Closeness { is_asked: true, may_look: false, is_allowed: true };
    assert_eq!(one(Output::default().u8(0x77).u32(9).u8(0b1001)), Message::Closeness { player: 9, closeness });
}
