// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bosses: their page, the two places for them, and the ones at the side.

use std::collections::BTreeMap;

use kinetix_protocol::{BossLine, BossPlace, BossPlaces, BossRank, BossSteps, ChosenBoss};

use super::*;

const SIDE: &str = "bosstiary-tracker";

fn today() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

fn boss_line(race: u16, rank: BossRank, kills: u32) -> BossLine {
    BossLine { race, rank, kills }
}

fn chosen(race: u16, price: u32) -> BossPlace {
    let rank = BossRank::Archfoe;
    BossPlace::Open(Some(ChosenBoss {
        race,
        rank,
        kills: 30,
        loot_bonus: 61,
        kill_bonus: 1,
        price,
        is_inactive: false,
    }))
}

fn places(places: [BossPlace; 3]) -> BeastNews {
    let known = vec![(3, BossRank::Nemesis), (1, BossRank::Bane)];
    let told = BossPlaces { points: 30, needed: 40, bonuses: [26, 27], places, known };
    BeastNews::Bosses(BossNews::Places(Box::new(told)))
}

impl Client {
    /// With five bosses, of which three were killed, and on one of their pages.
    fn with_bosses(tab: &str) -> Self {
        let mut client = Self::new();
        for path in [SIDE, "boss-cooldowns"] {
            client.stage.change(path, Value::Nil);
        }
        let boss = |(place, name): (usize, &&str)| {
            group(5, &[&[8, place as u8 + 1][..], &group(2, name.as_bytes()), &group(3, &[8, 21])].concat())
        };
        let names = ["Zulazza", "Orshabaal", "Ferumbras", "Morgaroth", "Ghazbaran"];
        client.game.races = Races::read(&names.iter().enumerate().flat_map(boss).collect::<Vec<_>>()).unwrap();
        let steps = |kills, points| BossSteps { kills, points };
        client.hear(BeastNews::Bosses(BossNews::Rules([
            steps([25, 100, 300], [5, 15, 30]),
            steps([5, 20, 60], [10, 30, 60]),
            steps([1, 3, 5], [10, 30, 60]),
        ])));
        client.stage.change(&format!("{CHOICE}.tab"), tab.into());
        client.stage.open_window(WINDOW);
        let asked = if tab == BOSSTIARY { BeastRequest::OpenBosses } else { BeastRequest::OpenBossPlaces };
        assert_eq!(client.step(), beasts([BeastRequest::Open, asked]));
        client.hear(BeastNews::Bosses(BossNews::All(vec![
            boss_line(1, BossRank::Bane, 24),
            boss_line(2, BossRank::Archfoe, 0),
            boss_line(3, BossRank::Nemesis, 5),
            boss_line(4, BossRank::Nemesis, 0),
            boss_line(5, BossRank::Nemesis, 1),
        ])));
        client
    }

    fn cards(&self) -> String {
        self.texts("cyclopedia.bosstiary.cards", "name").join(" ")
    }
}

#[test]
fn the_bosses_that_were_killed_come_first_and_can_be_sorted_out() {
    let mut client = Client::with_bosses(BOSSTIARY);
    assert_eq!(client.cards(), "Ferumbras Ghazbaran Zulazza ? ?");
    let first =
        |client: &Client, part: &str| client.stage.value(&format!("cyclopedia.bosstiary.cards.0.progress.{part}"));
    assert_eq!((first(&client, "mastery"), first(&client, "kills.is-done")), (true.into(), true.into()));
    assert!(!client.stage.is_true("cyclopedia.has-points"));

    client.click("#cyclopedia .boss-filter");
    assert_eq!(client.cards(), "Ferumbras Ghazbaran ? ?", "no bane");
    client.stage.change("cyclopedia-choice.bosses.no-kills", false.into());
    client.stage.change("cyclopedia-choice.bosses.mastery", false.into());
    client.step();
    assert_eq!(client.cards(), "Ghazbaran");
    Bosses::begin(&mut client.stage);
    client.stage.change("cyclopedia-choice.boss-search", "AZ".into());
    client.step();
    assert_eq!(client.cards(), "Ghazbaran Zulazza");
    client.stage.change("cyclopedia-choice.boss-search", "orsha".into());
    client.step();
    assert_eq!(client.cards(), "", "its name is not known yet");
}

#[test]
fn many_bosses_have_pages() {
    let mut client = Client::with_bosses(BOSSTIARY);
    let many = (1..=20).map(|race| boss_line(race, BossRank::Bane, u32::from(race == 20))).collect();
    client.hear(BeastNews::Bosses(BossNews::All(many)));
    let page = |client: &Client| (client.stage.number("cyclopedia.bosstiary.page"), client.cards().len());
    assert_eq!(client.stage.number("cyclopedia.bosstiary.pages"), Some(3.0));
    for _ in 0..4 {
        client.stage.change("cyclopedia-choice.boss-turn", 1.into());
        client.step();
    }
    assert_eq!(page(&client), (Some(3.0), 7), "four of them, and no further");
    client.stage.change("cyclopedia-choice.boss-turn", Value::Number(-1.0));
    client.step();
    assert_eq!(client.stage.number("cyclopedia.bosstiary.page"), Some(2.0));
    assert!(client.click("#cyclopedia .boss-search").is_empty());
}

#[test]
fn a_boss_is_followed_from_its_page_and_opened_from_the_side() {
    let mut client = Client::with_bosses(BOSSTIARY);
    assert_eq!(client.click("#cyclopedia .follow"), beasts([BeastRequest::Follow { race: 3, on: true }]));
    client.hear(BeastNews::Followed { bosses: false, all: vec![followed(1, 1, 9)] });
    assert!(!client.stage.is_true("cyclopedia.bosstiary.cards.0.follows"), "those are the creatures");
    client.hear(BeastNews::Followed { bosses: true, all: vec![followed(3, 5, 20)] });
    assert!(client.stage.is_true("cyclopedia.bosstiary.cards.0.follows"));
    assert_eq!(client.texts(&format!("{SIDE}.rows"), "name"), ["Ferumbras"]);
    assert_eq!(client.click("#cyclopedia .follow"), beasts([BeastRequest::Follow { race: 3, on: false }]));

    client.stage.close(WINDOW);
    client.stage.open_window(SIDE);
    client.step();
    let asked = client.click("#bosstiary-tracker .beast");
    assert_eq!(asked, beasts([BeastRequest::Open, BeastRequest::OpenBosses]));
    assert_eq!(client.stage.text("cyclopedia-choice.tab"), BOSSTIARY);
    client.stage.change("cyclopedia-choice.leave-boss", 3.into());
    assert_eq!(client.step(), beasts([BeastRequest::Follow { race: 3, on: false }]));
}

#[test]
fn what_is_learned_is_asked_again_only_in_sight() {
    let learned = || BeastNews::Bosses(BossNews::Learned(3));
    let mut client = Client::with_bosses(BOSSTIARY);
    assert_eq!(client.hear(learned()), beasts([BeastRequest::OpenBosses]));
    client.stage.change("cyclopedia-choice.tab", BOSS_SLOTS.into());
    assert_eq!(client.step(), beasts([BeastRequest::OpenBossPlaces]));
    assert_eq!(client.hear(learned()), beasts([BeastRequest::OpenBossPlaces]));
    client.stage.change("cyclopedia-choice.tab", "charms".into());
    assert!(client.step().is_empty() && client.hear(learned()).is_empty());
}

#[test]
fn a_boss_is_chosen_for_a_place_and_taken_out() {
    let mut client = Client::with_bosses(BOSS_SLOTS);
    client.hear(places([BossPlace::Open(None), BossPlace::Closed(1500), chosen(5, 0)]));
    let state = |client: &Client, place: &str| client.stage.text(&format!("cyclopedia.boss-slots.{place}.state"));
    assert_eq!((state(&client, "first"), state(&client, "second")), ("empty".into(), "closed".into()));
    assert_eq!(client.stage.number("cyclopedia.boss-slots.filled"), Some(75.0));
    assert_eq!(client.stage.text("cyclopedia.boss-slots.today.name"), "Ghazbaran");
    assert_eq!(client.texts("cyclopedia.boss-slots.first.bosses", "name"), ["Ferumbras", "Zulazza"]);

    client.stage.change("cyclopedia-choice.boss-choose", 1.into());
    assert!(client.step().is_empty(), "nothing was picked");
    client.click("#cyclopedia .boss-choice");
    assert!(client.stage.is_true("cyclopedia.boss-slots.first.can-choose"));
    client.stage.change("cyclopedia-choice.boss-search-1", "zul".into());
    client.step();
    assert!(!client.stage.is_true("cyclopedia.boss-slots.first.can-choose"), "what is out of sight is not picked");
    client.click("#cyclopedia .boss-choice");
    let asked = client.click("#cyclopedia .boss-choosing button");
    assert_eq!(asked, beasts([BeastRequest::ChooseBoss { place: 1, race: 1 }]));

    client.hear(places([chosen(1, 700), BossPlace::Open(None), BossPlace::Open(None)]));
    assert_eq!(client.stage.value("cyclopedia.boss-slots.today"), Value::Nil);
    client.stage.change("cyclopedia-choice.boss-remove", 1.into());
    assert!(client.step().is_empty(), "there is no gold for it");
    client.hear(places([chosen(1, 0), BossPlace::Open(None), BossPlace::Open(None)]));
    let asked = client.click("#cyclopedia .boss-remove");
    assert_eq!(asked, beasts([BeastRequest::ChooseBoss { place: 1, race: 0 }]));
    for wrong in [0, 3, 900] {
        client.stage.change("cyclopedia-choice.boss-remove", wrong.into());
        client.stage.change("cyclopedia-choice.boss-choose", wrong.into());
        assert!(client.step().is_empty());
    }
}

#[test]
fn the_waits_are_counted_and_sorted() {
    let mut client = Client::with_bosses(BOSSTIARY);
    client.stage.open_window("boss-cooldowns");
    client.stage.open_window(SIDE);
    client.hear(BeastNews::Followed { bosses: true, all: vec![followed(3, 5, 20)] });
    assert!(!client.stage.is_true("boss-cooldowns.has-any") && client.cyclopedia.wake_at().is_none());
    let (day, soon) = (today() + 2 * 86_400 + 3_630, today() + 90);
    client.hear(BeastNews::Bosses(BossNews::Waits(vec![(5, 9), (3, day), (1, soon)])));
    assert!(client.cyclopedia.wake_at().is_some());
    let names = |client: &Client| client.texts("boss-cooldowns.rows", "name");
    assert_eq!(names(&client), ["Zulazza", "Ferumbras", "Ghazbaran"], "the one without a wait is the last");
    let left = client.texts("boss-cooldowns.rows", "left");
    assert!(left[0].starts_with("1min ") && left[1] == "2d 1h 0min" && left[2] == "No Cooldown", "{left:?}");
    assert_eq!(client.stage.text(&format!("{SIDE}.rows.0.wait.text")), "2d 1h 0min");

    client.stage.change("layout.boss-cooldowns.order", "name".into());
    client.step();
    assert_eq!(names(&client), ["Ferumbras", "Ghazbaran", "Zulazza"]);
    client.stage.change("layout.boss-cooldowns.search", "ghaz".into());
    client.step();
    assert_eq!(names(&client), ["Ghazbaran"]);
    client.hear(BeastNews::Bosses(BossNews::Waits(vec![(5, 9)])));
    assert!(client.cyclopedia.wake_at().is_none(), "nothing is left to count");
}

#[test]
fn a_wait_is_written_as_in_the_official_client() {
    let client = Client::new();
    let written = |left| boss_waits::written(left, &client.stage);
    let expected = BTreeMap::from([
        (0, "No Cooldown"),
        (59, "59s"),
        (60, "1min"),
        (3_599, "59min 59s"),
        (3_600, "60min"),
        (3_660, "1h 1min"),
        (86_400, "24h 0min"),
        (90_061, "1d 1h 1min"),
    ]);
    for (left, text) in expected {
        assert_eq!(written(left), text);
    }
}
