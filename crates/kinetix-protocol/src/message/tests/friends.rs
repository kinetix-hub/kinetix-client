// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn news(package: Output) -> FriendNews {
    let Message::Friends(news) = one(package) else { panic!("not the friends") };
    *news
}

fn told(kind: u8) -> Output {
    Output::default().u8(0x74).u8(kind)
}

fn figure(out: Output) -> Output {
    out.u16(130).u8(1).u8(2).u8(3).u8(4).u8(3)
}

fn knight() -> Outfit {
    Outfit { look: 130, colors: [1, 2, 3, 4], addons: 3, ..Outfit::default() }
}

#[test]
fn what_went_wrong_and_the_notices_are_read() {
    assert_eq!(news(told(0).u8(0)), FriendNews::NoMainCharacter);
    assert_eq!(news(told(0).u8(1).text("No.")), FriendNews::Refused("No.".into()));
    assert_eq!(news(told(0).u8(2)), FriendNews::NobodyFound);
    assert_eq!(news(told(1)), FriendNews::Invited);
    assert_eq!(news(told(7)), FriendNews::Befriended);
    assert_eq!(one(told(9)), Message::Later(0x74));
}

#[test]
fn the_friends_and_the_invitations_are_read() {
    let begun = told(2).u16(1).u32(7).u32(9).text("Ana").text("Hero").text("Knight").text("A").u16(8);
    let ana = Friend {
        account: 7,
        character: 9,
        name: "Ana".into(),
        title: "Hero".into(),
        vocation: "Knight".into(),
        world: "A".into(),
        level: 8,
        outfit: knight(),
        group: 2,
        since: 5,
    };
    assert_eq!(news(figure(begun).u8(2).u32(5)), FriendNews::Friends(vec![ana]));
    let invitation =
        Invitation { is_received: true, account: 7, name: "Ana".into(), title: String::new(), by: "Bia".into(), at: 5 };
    let sent = told(3).u16(1).u8(1).u32(7).text("Ana").text("").text("Bia").u32(5);
    assert_eq!(news(sent), FriendNews::Invitations(vec![invitation]));
    let blocked = Blocked { account: 7, name: "Ana".into(), at: 5 };
    assert_eq!(news(told(4).u16(1).u32(7).text("Ana").u32(5)), FriendNews::Blocked(vec![blocked]));
}

#[test]
fn an_account_is_read_with_what_it_tells() {
    let members = |out: Output| {
        let begun = out.u8(1).u32(9).text("Ana").u8(1).text("").text("Knight").text("A").u16(8).u8(1);
        figure(begun)
    };
    let ana = AccountCharacter {
        number: 9,
        name: "Ana".into(),
        is_main: true,
        title: String::new(),
        vocation: "Knight".into(),
        world: "A".into(),
        level: 8,
        is_online: true,
        outfit: knight(),
    };
    let mut found = FoundAccount { account: 7, is_known: true, is_blocked: false, facts: None, characters: vec![ana] };
    let secret = members(told(5).u32(7).u8(1).u8(0).u8(0));
    assert_eq!(news(secret), FriendNews::Account(found.clone()));
    found.facts = Some(AccountFacts {
        is_online: true,
        last_login: 5,
        has_premium: true,
        loyalty: "Sage".into(),
        badges: vec![(2, "Veteran".into())],
    });
    let facts = told(5).u32(7).u8(1).u8(0).u8(1).u8(1).u32(5).u8(1).text("Sage").u8(1).u32(2).text("Veteran");
    assert_eq!(news(members(facts)), FriendNews::Account(found));
}

#[test]
fn the_badges_and_who_sees_what_are_read() {
    let badge = Badge { number: 2, name: "V".into(), about: "x".into(), is_own: true, is_shown: false };
    let badges = told(6).u8(1).u32(2).text("V").text("x").u8(1).u8(0);
    assert_eq!(news(badges), FriendNews::Badges(vec![badge]));
    let rule = Openness { group: 3, characters: true, account: false, inspection: true };
    assert_eq!(news(told(8).u8(1).u8(3).u8(1).u8(0).u8(1)), FriendNews::Rules(vec![rule]));
}
