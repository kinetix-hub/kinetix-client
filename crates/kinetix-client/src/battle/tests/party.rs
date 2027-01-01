// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The list of the party.

use super::*;

const LIST: u8 = PARTY;
const BENTO: u32 = 12;

fn member() -> Player {
    let mut player = Player::new();
    player.hear(Message::Standing(Standing { has_premium: true, vocation: 4, has_shield: true, has_prey: true }));
    for (id, shield) in [(OWN, 4), (BENTO, 3)] {
        tell(&mut player, id, News::Shield(shield));
    }
    player.battle.toggle_party(&mut player.stage);
    assert_eq!(player.step(), None);
    player
}

fn tell(player: &mut Player, id: u32, news: News) {
    player.hear(Message::Creature { id, news });
}

fn row(player: &Player, index: usize, part: &str) -> String {
    player.stage.text(&format!("battle.{LIST}.creatures.{index}.{part}"))
}

#[test]
fn who_is_in_the_party_is_listed_even_out_of_sight() {
    let mut player = member();
    assert!(player.stage.interface.is_open("battle#254"));
    assert_eq!(player.stage.text("battle.254.title"), "Party List");
    // Without the player, as in the official client.
    assert_eq!(player.names(LIST), ["Bento"]);
    // What is left is only known of who is near.
    assert_eq!((row(&player, 0, "step"), row(&player, 0, "life")), ("far".into(), "100".into()));
    for news in [News::IsNear(true), News::Health(40), News::Mana(30)] {
        tell(&mut player, BENTO, news);
    }
    player.step();
    let parts = ["step", "life", "mana", "state"].map(|part| row(&player, 0, part));
    assert_eq!(parts, ["60", "40", "30", "near"]);
    let bar = player.stage.interface.area("#battle#254 .mana").or(player.stage.interface.area("#battle .mana"));
    assert!(bar.is_some());
    // Leaves the sight, and stays there.
    player.hear(Message::Removed(kinetix_protocol::Place::Creature(BENTO)));
    player.step();
    assert_eq!((player.names(LIST), row(&player, 0, "state")), (vec!["Bento".to_owned()], "away".into()));
    assert!(!player.names(0).contains(&"Bento".to_owned()));
    // The other lists have no mana.
    assert_eq!(player.stage.value("battle.0.creatures.0.mana"), Value::Nil);
    tell(&mut player, BENTO, News::Shield(0));
    player.step();
    assert!(player.names(LIST).is_empty());
}

#[test]
fn what_serves_the_party_is_in_its_list() {
    let mut player = member();
    for (id, master) in [(11, BENTO), (14, 99)] {
        tell(&mut player, id, News::Kind(Kind::Servant(master)));
    }
    player.step();
    assert_eq!(player.names(LIST), ["Rat", "Bento"]);
    assert_eq!(player.stage.value("battle.254.creatures.0.mana"), Value::Nil);
    player.stage.change("layout.battle.lists.254.hidden.summons", true.into());
    player.step();
    assert_eq!(player.names(LIST), ["Bento"]);
    let filters = |list: &str| match player.stage.value(&format!("battle.{list}.filters")) {
        Value::List(rows) => rows.len(),
        other => panic!("{other:?}"),
    };
    assert_eq!((filters("254"), filters("0")), (1, 2));
}

#[test]
fn it_is_for_premium_accounts_and_is_remembered() {
    let mut player = Player::new();
    player.battle.toggle_party(&mut player.stage);
    assert_eq!(player.step(), Some(NEEDS_PREMIUM));
    assert_eq!(player.step(), None);
    assert!(!player.stage.interface.is_open("battle#254"));

    let mut player = member();
    player.stage.change("layout.battle.lists.254.name", "Friends".into());
    player.step();
    assert_eq!(player.stage.text("battle.254.title"), "Friends");
    for is_open in [false, true] {
        player.battle.toggle_party(&mut player.stage);
        player.step();
        assert_eq!(player.stage.interface.is_open("battle#254"), is_open);
        assert_eq!(player.stage.text("layout.battle.lists.254.name"), "Friends");
    }
    // It counts among the others.
    let lists = (0..MOST_LISTS - 1).map(|id| (id.to_string(), Value::map([("open", true.into())])));
    let party = ("254".to_owned(), Value::map([("open", true.into())]));
    player.stage.change("layout.battle.lists", Value::Map(lists.chain([party]).collect()));
    player.stage.change("layout.battle.more", true.into());
    assert_eq!(player.step(), Some(TOO_MANY));
    player.stage.close("battle#254");
    player.step();
    let lists = (0..MOST_LISTS).map(|id| (id.to_string(), Value::map([("open", true.into())])));
    player.stage.change("layout.battle.lists", Value::Map(lists.collect()));
    player.step();
    player.stage.change("layout.battle.party", true.into());
    assert_eq!(player.step(), Some(TOO_MANY_FOR_PARTY));
}

#[test]
fn the_menu_of_each_list_has_what_it_can_do() {
    let mut player = member();
    let mut entries = |list: u8| {
        let area = player.stage.interface.area(&format!("#battle.party-{} .menu", list == LIST)).unwrap();
        player.stage.interface.pointer_moved(area.x + 3.0, area.y + 3.0);
        player.stage.interface.pointer_pressed();
        player.stage.interface.pointer_released();
        player.stage.update();
        player.stage.update();
        let id = |index: usize| player.stage.text(&format!("menu.entries.{index}.id"));
        let ids: Vec<_> = (0..4).map(id).collect();
        player.stage.interface.close("context-menu");
        ids
    };
    assert_eq!(entries(LIST), ["name:", "", "sort:age", "sort:-age"]);
    assert_eq!(entries(0), ["name:", "another:", "", "sort:age"]);
}
