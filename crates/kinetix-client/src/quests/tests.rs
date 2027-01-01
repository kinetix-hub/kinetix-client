// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The log of the quests and the missions at the side, with the real files and without a window.

use std::time::Duration;

use kinetix_protocol::Followed;

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    quests: Quests,
    layouts: Layouts,
    now: Instant,
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        let mut client = Self { stage, quests: Quests::default(), layouts: Layouts::default(), now: Instant::now() };
        client.quests.open(&mut client.stage, &client.layouts);
        client
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let orders = self.quests.update(self.now, &mut self.stage, &self.layouts);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn click(&mut self, selector: &str) -> Vec<Order> {
        self.stage.click(selector).unwrap_or_else(|| panic!("nothing matches '{selector}'"));
        self.step()
    }

    fn hear(&mut self, message: &Message) -> Vec<Order> {
        self.quests.hear(message, self.now);
        self.step()
    }

    /// With four quests: one done, one hidden and one pinned.
    fn with_log() -> Self {
        let mut client = Self::new();
        client.step();
        (client.quests.hidden, client.quests.pinned) = (vec![3, 99], vec![4]);
        client.stage.open_window(WINDOW);
        assert_eq!(client.step(), [Order::AskQuests]);
        let names = [(1, "Banshee", false), (2, "Ape City", true), (3, "Cults", false), (4, "Dawnport", false)];
        let all = names.map(|(number, name, is_done)| Quest { number, name: name.into(), is_done });
        assert_eq!(client.hear(&Message::Quests(all.into())), [Order::AskMissions(4)], "the first one is seen");
        client
    }

    fn rows(&mut self, path: &str) -> Vec<String> {
        self.step();
        let Value::List(rows) = self.stage.value(path) else { return Vec::new() };
        rows.iter()
            .map(|row| match row.get("name") {
                Some(Value::Text(name)) => name.clone(),
                _ => String::new(),
            })
            .collect()
    }
}

fn mission(number: u16, name: &str) -> Mission {
    Mission { number, name: name.into(), text: format!("About {name}"), is_done: false }
}

fn followed(number: u16, quest: u16, name: &str) -> Followed {
    Followed { quest, quest_name: format!("Quest {quest}"), mission: mission(number, name) }
}

fn follow(missions: &[u16]) -> [Order; 1] {
    [Order::FollowMissions { missions: missions.into(), new: true, lets_go: true }]
}

#[test]
fn quests_are_sorted_hidden_and_pinned() {
    let mut client = Client::with_log();
    assert_eq!(client.rows("quests.rows"), ["Dawnport", "Ape City", "Banshee"]);
    assert_eq!([client.stage.number("quests.done"), client.stage.number("quests.hidden")], [Some(1.0); 2]);
    for (order, names) in [
        ("name-backwards", ["Dawnport", "Banshee", "Ape City"]),
        ("done-first", ["Dawnport", "Ape City", "Banshee"]),
        ("done-last", ["Dawnport", "Banshee", "Ape City"]),
    ] {
        client.stage.change("quest-choice.order", order.into());
        assert_eq!(client.rows("quests.rows"), names, "{order}");
    }
    client.stage.change("quest-choice.order", "name".into());
    client.stage.change("layout.quests.shows-done", false.into());
    client.stage.change("layout.quests.shows-hidden", true.into());
    assert_eq!(client.rows("quests.rows"), ["Dawnport", "Banshee", "Cults"]);
    client.stage.change("quest-choice.search", "BAN".into());
    client.stage.update();
    assert_eq!(client.step(), [Order::AskMissions(1)], "the chosen one is no longer there");
    assert_eq!(client.rows("quests.rows"), ["Banshee"]);
}

#[test]
fn the_buttons_of_a_line_pin_and_hide_it() {
    let mut client = Client::with_log();
    assert!(client.click("#quest-log .quests table-row:checked .pin").is_empty());
    assert_eq!(client.rows("quests.rows"), ["Ape City", "Banshee", "Dawnport"]);
    assert_eq!(client.stage.number("quest-choice.quest"), Some(4.0), "it stays chosen");
    assert_eq!(client.click("#quest-log .quests table-row:checked .hide"), [Order::AskMissions(2)]);
    assert_eq!(client.rows("quests.rows"), ["Ape City", "Banshee"]);
    let kept = client.quests.kept();
    assert_eq!(numbers(Some(&kept), "hidden", 9), [3, 4]);
    assert!(numbers(Some(&kept), "pinned", 9).is_empty());
}

#[test]
fn a_mission_is_read_and_followed_when_the_server_agrees() {
    let mut client = Client::with_log();
    let all = vec![mission(8, "Tea"), mission(7, "Cure")];
    client.hear(&Message::Missions { quest: 2, all: all.clone() });
    assert!(client.rows("quests.missions").is_empty(), "of another quest");
    client.hear(&Message::Missions { quest: 4, all });
    assert_eq!(client.rows("quests.missions"), ["Cure", "Tea"]);
    assert_eq!(client.stage.text("quests.mission.text"), "About Cure");
    assert_eq!(client.click("#quest-log .follow checkbox"), follow(&[7]));
    assert!(!client.stage.is_true("quest-choice.follows"), "nothing was told yet");
    client.hear(&Message::Followed { free: 0, all: vec![followed(7, 4, "Cure")] });
    assert!(client.stage.is_true("quest-choice.follows"));
    assert_eq!(client.click("#quest-log .follow checkbox"), follow(&[]));
    client.stage.change("quest-choice.mission", 8_u32.into());
    client.step();
    assert!(client.stage.is_true("quests.mission.is-full"));
    assert!(client.click("#quest-log .follow checkbox").is_empty(), "there is no room");
    let mut changed = followed(8, 4, "Tea");
    changed.mission.text = "Drink it".into();
    client.hear(&Message::FollowedChanged(Box::new(changed)));
    assert_eq!(client.stage.text("quests.mission.text"), "Drink it");
}

#[test]
fn the_ones_at_the_side_are_kept_sorted_and_shown_in_the_log() {
    let mut client = Client::new();
    client.quests.hear(&Message::Followed { free: 3, all: vec![followed(5, 2, "Tea")] }, client.now);
    let kept: Table =
        toml::from_str("followed = [5, 6, -1, 70000]\nfollowed-pinned = [6]\nfollows-new = true").unwrap();
    client.quests.tracker.open(Some(&Kind::Table(kept)));
    assert_eq!(client.step(), follow(&[5, 6]), "the ones of the server and of the file");
    assert!(client.step().is_empty(), "only once");
    client.stage.open_window("quest-tracker");
    let all = vec![followed(5, 2, "Tea"), followed(6, 9, "Cure"), followed(9, 1, "War")];
    client.hear(&Message::Followed { free: 2, all });
    assert_eq!(client.rows("quest-tracker.rows"), ["Cure", "War", "Tea"]);
    let is_new =
        |client: &Client| [0, 1, 2].map(|row| client.stage.is_true(&format!("quest-tracker.rows.{row}.is-new")));
    assert_eq!(is_new(&client), [false, true, true]);
    assert!(client.quests.wake_at().is_some());
    client.now += Duration::from_secs(5);
    client.step();
    assert_eq!((is_new(&client), client.quests.wake_at()), ([false; 3], None));

    client.click("#quest-tracker .pin:checked");
    assert_eq!(client.rows("quest-tracker.rows"), ["War", "Tea", "Cure"]);
    client.stage.change("quest-choice.show", 5_u32.into());
    assert_eq!(client.step(), [Order::AskQuests]);
    let quest = |number, name: &str| Quest { number, name: name.into(), is_done: false };
    let orders = client.hear(&Message::Quests(vec![quest(1, "One"), quest(2, "Two")]));
    assert_eq!(orders, [Order::AskMissions(2)]);
    client.hear(&Message::Missions { quest: 2, all: vec![mission(4, "Ale"), mission(5, "Tea")] });
    assert_eq!(client.stage.number("quest-choice.mission"), Some(5.0));
}

#[test]
fn missions_leave_the_side_by_the_menu() {
    let mut client = Client::new();
    client.step();
    let mut done = followed(6, 9, "Cure");
    done.mission.is_done = true;
    client.hear(&Message::Followed { free: 2, all: vec![followed(5, 2, "Tea"), done] });
    client.stage.change("quest-choice.leave", "done".into());
    assert_eq!(client.step(), follow(&[5]));
    client.stage.change("quest-choice.leave", "all".into());
    assert_eq!(client.step(), follow(&[]));
    client.stage.change("quest-choice.follow", 6_u32.into());
    assert_eq!(client.step(), follow(&[5]));
    client.stage.change("layout.quests.lets-go", false.into());
    assert_eq!(client.step(), [Order::FollowMissions { missions: vec![5, 6], new: true, lets_go: false }]);
    client.quests.close(&mut client.stage);
    client.stage.update();
    assert_eq!(client.stage.value("quest-tracker"), Value::Nil);
    assert!(client.quests.wake_at().is_none());
}
