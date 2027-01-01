// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The list without a server.

use kinetix_protocol::{Standing, Vip, VipGroup};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    state: State,
    vips: Vips,
    now: Instant,
}

fn vip(number: u32, name: &str, state: VipState, icon: u32, groups: &[u8]) -> Message {
    let (name, groups) = (name.to_owned(), groups.to_vec());
    let vip = Vip { number, name, state, icon, groups, tells: number == 1, ..Vip::default() };
    Message::Vips(Box::new(VipNews::Told(vip)))
}

fn moved(number: u32, state: VipState) -> Message {
    Message::Vips(Box::new(VipNews::Moved { number, state }))
}

fn groups(free: u8) -> Message {
    let group = |number, name: &str, is_own| VipGroup { number, name: name.into(), is_own };
    let all = vec![group(1, "Enemies", false), group(2, "Friends", false), group(4, "Hunt", true)];
    Message::Vips(Box::new(VipNews::Groups { all, free }))
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE, LAYOUT, EDIT, NAME] {
            stage.change(path, Value::Nil);
        }
        let mut client = Self { stage, state: State::default(), vips: Vips::default(), now: Instant::now() };
        client.vips.open(&Layouts::default());
        client.hear(&groups(4));
        client.hear(&vip(1, "Dorn", VipState::Offline, 3, &[1]));
        client.hear(&vip(2, "ana", VipState::Online, 0, &[4, 2]));
        client.hear(&vip(3, "Bento", VipState::Training, 7, &[]));
        client.hear(&vip(4, "Caio", VipState::Online, 7, &[]));
        client
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let mut orders = self.vips.update(self.now, &self.state, &mut self.stage, &Layouts::default());
        for order in &orders {
            self.state.asked(order);
        }
        orders.extend(self.vips.update(self.now, &self.state, &mut self.stage, &Layouts::default()));
        self.stage.update();
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn hear(&mut self, message: &Message) {
        self.state.apply(message, &|_| false).unwrap();
        self.vips.hear(message, self.now);
        assert_eq!(self.step(), []);
    }

    fn choose(&mut self, name: &str, value: impl Into<Value>) -> Vec<Order> {
        self.stage.change(&format!("{CHOICE}.{name}"), value.into());
        self.step()
    }

    /// The title of each part and the names in it.
    fn shown(&self) -> Vec<(String, Vec<String>)> {
        let list = |value: Option<&Value>| {
            if let Some(Value::List(list)) = value { list.to_vec() } else { panic!("no list") }
        };
        let text = |value: &Value, name: &str| {
            if let Some(Value::Text(text)) = value.get(name) { text.clone() } else { String::new() }
        };
        let vips = self.stage.value(DATA);
        let parts = list(vips.get("parts")).into_iter();
        let names = |part: &Value| list(part.get("rows")).iter().map(|row| text(row, "name")).collect();
        parts.map(|part| (text(&part, "title"), names(&part))).collect()
    }

    fn names(&self) -> Vec<String> {
        self.shown().into_iter().flat_map(|(_, names)| names).collect()
    }

    fn state_of(&self, name: &str) -> Value {
        let at = self.names().iter().position(|known| known == name).unwrap();
        self.stage.value(&format!("vips.parts.0.rows.{at}.state"))
    }
}

fn asks(request: VipRequest) -> Vec<Order> {
    vec![Order::Vip(request)]
}

#[test]
fn who_is_there_comes_first_and_the_last_choice_counts_most() {
    let mut client = Client::new();
    assert_eq!(client.names(), ["ana", "Caio", "Bento", "Dorn"]);
    client.choose("sort", "type");
    assert_eq!(client.names(), ["Caio", "Bento", "Dorn", "ana"]);
    client.choose("sort", "name");
    assert_eq!(client.names(), ["ana", "Bento", "Caio", "Dorn"]);
    client.stage.change("layout.vips.hides-away", true.into());
    client.step();
    assert_eq!(client.names(), ["ana", "Bento", "Caio"]);
}

#[test]
fn groups_are_by_name_and_who_is_in_none_comes_last() {
    let mut client = Client::new();
    client.stage.change("layout.vips.shows-groups", true.into());
    client.step();
    let part = |title: &str, names: &[&str]| (title.to_owned(), names.iter().map(|&name| name.to_owned()).collect());
    let all = [
        part("Enemies", &["Dorn"]),
        part("Friends", &["ana"]),
        part("Hunt", &["ana"]),
        part("No Group", &["Caio", "Bento"]),
    ];
    assert_eq!(client.shown(), all);
    // Only the ones that the player made can change.
    assert_eq!(client.choose("remove-group", 1), []);
    assert_eq!(client.choose("name-group", 1), []);
    assert!(!client.stage.interface.is_open(NAME));
    assert_eq!(client.choose("remove-group", 4), asks(VipRequest::RemoveGroup(4)));
}

#[test]
fn what_is_kept_comes_back() {
    let mut sorting = Sorting::default();
    sorting.sort_by("type");
    (sorting.hides_away, sorting.shows_groups) = (true, true);
    assert_eq!(Sorting::read(Some(&sorting.kept())), sorting);
    let bad: toml::Value = toml::from_str("by = [\"type\", 3, \"x\"]\nhides-away = 1").unwrap();
    sorting = Sorting::default();
    sorting.sort_by("type");
    assert_eq!(Sorting::read(Some(&bad)), sorting);
}

#[test]
fn who_comes_is_lit_heard_and_told() {
    let mut client = Client::new();
    client.stage.interface.take_sounds();
    client.hear(&moved(1, VipState::Online));
    assert_eq!(client.state_of("Dorn"), "lit".into());
    assert_eq!(client.vips.take_told(), ["Dorn has logged in."]);
    assert_eq!(client.stage.interface.take_sounds(), [ENTERS]);
    client.now = client.vips.wake_at().unwrap();
    client.step();
    assert_eq!(client.state_of("Dorn"), "online".into());
    assert_eq!(client.vips.wake_at(), None);
    // To train is not to go, and nobody asked to be told of the others.
    client.hear(&moved(1, VipState::Training));
    client.hear(&moved(2, VipState::Offline));
    client.hear(&moved(2, VipState::Online));
    assert!(client.vips.take_told().is_empty());
    assert_eq!(client.stage.interface.take_sounds(), [LEAVES, ENTERS]);
}

#[test]
fn names_are_asked_for() {
    let mut client = Client::new();
    client.choose("add", "vip");
    assert_eq!(client.stage.text("vip-name.about"), "vip");
    client.stage.change("vip-name.text", "  Eva ".into());
    assert_eq!(client.choose("agreed", true), asks(VipRequest::Add("Eva".into())));
    assert!(!client.stage.interface.is_open(NAME));
    client.choose("add", "group");
    assert_eq!(client.choose("agreed", true), [], "without a name");
    client.choose("name-group", 4);
    assert_eq!(client.stage.text("vip-name.text"), "Hunt");
    assert_eq!(client.choose("agreed", true), [], "the same name");
    client.choose("name-group", 4);
    client.stage.change("vip-name.text", "Team".into());
    assert_eq!(client.choose("agreed", true), asks(VipRequest::NameGroup(4, "Team".into())));
}

#[test]
fn without_room_there_are_no_more_groups() {
    let mut client = Client::new();
    client.hear(&groups(0));
    client.choose("add", "group");
    assert!(!client.stage.interface.is_open(NAME));
    assert_eq!(client.vips.take_told(), [NEEDS_PREMIUM]);
    let standing = Standing { has_premium: true, ..Standing::default() };
    client.state.apply(&Message::Standing(standing), &|_| false).unwrap();
    client.choose("add", "group");
    assert_eq!(client.stage.text("vip-name.about"), "full");
    assert_eq!(client.choose("agreed", true), []);
}

#[test]
fn what_the_player_changes_is_seen_at_once() {
    let mut client = Client::new();
    client.choose("edit", 2);
    assert!(client.stage.interface.is_open(EDIT));
    client.stage.change("vip-edit.icon", 5.into());
    client.stage.change("vip-edit.about", "healer".into());
    client.stage.change("vip-edit.tells", true.into());
    // By name: Enemies, Friends and Hunt.
    client.stage.change("vip-edit.groups.0.is-in", true.into());
    client.stage.change("vip-edit.groups.2.is-in", false.into());
    let (about, groups) = ("healer".to_owned(), vec![1, 2]);
    let change = VipRequest::Change { number: 2, about, icon: 5, tells: true, groups };
    assert_eq!(client.choose("agreed", true), asks(change));
    assert_eq!(client.stage.value("vips.parts.0.rows.0.icon"), 5.into());
    assert_eq!(client.choose("remove", 2), asks(VipRequest::Remove(2)));
    assert_eq!(client.names(), ["Caio", "Bento", "Dorn"]);
    // It is gone.
    assert_eq!(client.choose("remove", 2), []);
}
