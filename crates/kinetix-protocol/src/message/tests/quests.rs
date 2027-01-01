// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn mission(number: u16, name: &str, is_done: bool) -> Mission {
    Mission { number, name: name.into(), text: "Do it".into(), is_done }
}

#[test]
fn the_quests_and_the_missions_of_one_are_read() {
    let out = Output::default().u8(0xF0).u16(2).u16(6).text("The Ape City").u8(1).u16(9).text("Killing").u8(0);
    let quest = |number, name: &str, is_done| Quest { number, name: name.into(), is_done };
    assert_eq!(one(out), Message::Quests(vec![quest(6, "The Ape City", true), quest(9, "Killing", false)]));
    let out = Output::default().u8(0xF1).u16(6).u8(2);
    let out = out.u16(1058).text("The Tea (completed)").text("Do it").u16(1059).text("The Cure").text("Do it");
    let all = vec![mission(1058, "The Tea", true), mission(1059, "The Cure", false)];
    assert_eq!(one(out), Message::Missions { quest: 6, all });
}

#[test]
fn the_followed_missions_come_together_or_one_at_a_time() {
    let add = |out: Output| out.u16(1058).u16(6).text("The Ape City").text("The Tea (completed)").text("Do it");
    let followed = Followed { quest: 6, quest_name: "The Ape City".into(), mission: mission(1058, "The Tea", true) };
    let all = add(Output::default().u8(0xD0).u8(1).u8(4).u8(1));
    assert_eq!(one(all), Message::Followed { free: 4, all: vec![followed.clone()] });
    let changed = add(Output::default().u8(0xD0).u8(0));
    assert_eq!(one(changed), Message::FollowedChanged(Box::new(followed)));
}
