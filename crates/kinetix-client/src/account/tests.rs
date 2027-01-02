// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The windows of the account, without the site and without the server.

use kinetix_net::World;
use kinetix_ui::{Key, Keyboard};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Player {
    stage: Stage,
    entrance: Entrance,
}

impl Player {
    fn new() -> Self {
        let given = ["--root", PROJECT].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1280, 720, 1.0);
        // Nothing listens there, and the question fails at once.
        let configuration =
            Configuration::of_tests("http://127.0.0.1:9/login", &[("get-premium", "https://example.com")]);
        let folder = std::env::temp_dir().join("kinetix-nothing-here");
        let entrance = Entrance::open(Ok(configuration), Some(folder), &mut stage);
        let mut new = Self { stage, entrance };
        new.stage.change("login.remember", Value::Bool(false));
        new.step();
        new
    }

    /// One turn of the window.
    fn step(&mut self) -> Option<Request> {
        self.stage.update();
        let mut asked = self.entrance.update(&mut self.stage);
        for command in std::mem::take(&mut self.stage.requests) {
            asked = self.entrance.obey(command, &mut self.stage, || {}).or(asked);
        }
        self.stage.update();
        self.stage.paint(|_| {});
        asked
    }

    fn key(&mut self, key: Key) -> Option<Request> {
        assert!(self.stage.interface.key(key, false));
        self.step()
    }

    fn write(&mut self, text: &str) {
        self.stage.interface.write(text);
        self.step();
    }

    fn click(&mut self, selector: &str) -> Option<Request> {
        self.stage.click(selector).unwrap();
        self.step()
    }

    fn is_open(&self, windows: &[&str]) -> bool {
        ["login", "code", "characters", "notice"]
            .iter()
            .all(|window| self.stage.interface.is_open(window) == windows.contains(window))
    }

    /// As if the site had answered.
    fn answer(&mut self, answer: Result<Answer, SiteError>) {
        self.stage.close("notice");
        self.entrance.step = Step::Outside;
        self.entrance.answered(answer, &mut self.stage);
        self.step();
    }

    /// The names of the table, from the first row to the last one.
    fn names(&self) -> Vec<String> {
        let Value::List(rows) = self.stage.value("characters.rows") else { return Vec::new() };
        let names: Vec<_> =
            (0..rows.len()).map(|row| self.stage.text(&format!("characters.rows.{row}.name"))).collect();
        let shown: Vec<_> = self.stage.interface.texts().collect();
        assert!(names.iter().all(|name| shown.contains(&name.as_str())));
        names
    }
}

fn account() -> Account {
    let one = |name: &str, level, is_hidden| Character {
        name: name.into(),
        world: 3,
        level,
        vocation: "None".into(),
        is_hidden,
        ..Character::default()
    };
    Account {
        session: "session".into(),
        is_premium: true,
        premium_until: 0,
        characters: vec![one("Bia", 8, false), one("Caio", 5, true), one("Ana", 90, false)],
        worlds: vec![World { id: 3, name: "Kinetix".into(), host: "127.0.0.1".into(), port: 7172, rules: 0 }],
    }
}

#[test]
fn the_keyboard_is_enough_to_log_in() {
    let mut player = Player::new();
    assert!(player.is_open(&["login"]));
    player.write("ana@example.com");
    // Without a password there is nothing to ask.
    player.key(Key::Enter);
    assert!(player.is_open(&["login"]));
    player.key(Key::Tab);
    player.write("p\u{e3}o 1");
    assert_eq!(player.stage.text("login.email"), "ana@example.com");
    assert_eq!(player.stage.text("secret.password"), "p\u{e3}o 1");
    assert!(player.stage.interface.texts().all(|text| !text.contains("p\u{e3}o")));
    player.stage.interface.select_all();
    assert_eq!(player.stage.interface.selected(), None);
    player.key(Key::Enter);
    assert!(player.is_open(&["login", "notice"]));
    assert_eq!(player.stage.text("secret.password"), "");
    player.click("#notice #cancel");
    assert!(player.is_open(&["login"]) && player.entrance.typed.is_none());
}

#[test]
fn only_the_links_of_the_configuration_can_be_opened() {
    let mut player = Player::new();
    player.answer(Ok(Answer::Entered(account())));
    player.stage.change("account.kind", Value::Text("free".into()));
    player.step();
    player.stage.click("#get-premium").unwrap();
    player.stage.update();
    let asked = std::mem::take(&mut player.stage.requests);
    assert!(matches!(&asked[..], [Command::OpenLink(name)] if name == "get-premium"), "{asked:?}");
    player.stage.click("#manage-account").unwrap();
    player.stage.update();
    assert!(player.stage.requests.is_empty(), "{:?}", player.stage.requests);
}

#[test]
fn a_site_that_is_not_there_is_told() {
    let mut player = Player::new();
    player.write("ana@example.com");
    player.key(Key::Tab);
    player.write("secret");
    player.click("#enter");
    let limit = Instant::now() + Duration::from_secs(30);
    while matches!(player.entrance.step, Step::Asking(_)) && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(5));
        player.step();
    }
    assert_eq!(player.stage.text("notice.about"), "unreachable");
    player.key(Key::Enter);
    assert!(player.is_open(&["login"]));
}

#[test]
fn what_is_behind_a_notice_does_not_answer() {
    let mut player = Player::new();
    player.answer(Ok(Answer::Refused("Wrong password.".into())));
    assert!(player.stage.interface.texts().any(|text| text == "Wrong password."));
    assert!(player.stage.interface.texts().all(|text| !text.contains("notice.")));
    let before = player.stage.text("login.show-email");
    player.click("#show-email");
    player.write("lost");
    assert_eq!((player.stage.text("login.show-email"), player.stage.text("login.email")), (before, String::new()));
    player.key(Key::Escape);
    assert!(player.is_open(&["login"]));
    player.click("#show-email");
    assert!(player.stage.is_true("login.show-email"));
}

#[test]
fn a_code_is_asked_with_what_was_typed() {
    let mut player = Player::new();
    let typed = Credentials { email: "ana@example.com".into(), password: "secret".into(), code: None };
    player.entrance.typed = Some((CodeKind::App, typed));
    player.answer(Ok(Answer::NeedsCode { kind: CodeKind::Email, text: "Sent.".into() }));
    assert!(player.is_open(&["login", "code"]));
    player.write(" 123 ");
    player.key(Key::Enter);
    let (kind, typed) = player.entrance.typed.as_ref().unwrap();
    assert_eq!((*kind, typed.password.as_str()), (CodeKind::Email, "secret"));
    assert_eq!(typed.code, Some((CodeKind::Email, "123".into())));
    player.answer(Ok(Answer::Refused("Wrong code.".into())));
    player.key(Key::Enter);
    // To try again without typing the password.
    assert!(player.is_open(&["login", "code"]) && player.entrance.typed.is_some());
    player.key(Key::Escape);
    assert!(player.is_open(&["login"]) && player.entrance.typed.is_none());
}

#[test]
fn a_character_is_chosen_and_enters() {
    let mut player = Player::new();
    player.answer(Ok(Answer::Entered(account())));
    assert!(player.is_open(&["characters"]));
    assert_eq!(player.names(), ["Ana", "Bia"]);
    player.click("#characters table-title#level");
    assert_eq!(player.names(), ["Bia", "Ana"]);
    player.click("#characters table-title#level");
    assert_eq!(player.names(), ["Ana", "Bia"]);
    player.click("#characters checkbox");
    assert_eq!(player.names(), ["Ana", "Bia", "Caio"]);
    player.key(Key::Down);
    player.key(Key::Down);
    player.key(Key::Down);
    assert_eq!(player.stage.text("characters.chosen"), "Caio");
    let Some(Request::Enter(target, request)) = player.key(Key::Enter) else { panic!("nobody entered") };
    assert_eq!((target.address.as_str(), target.world.as_str()), ("127.0.0.1:7172", "Kinetix"));
    assert_eq!((request.character.as_str(), request.session.as_str()), ("Caio", "session"));
    assert!(player.is_open(&["characters", "notice"]));
    assert!(matches!(player.key(Key::Escape), Some(Request::GiveUp)));
    assert!(player.is_open(&["characters"]));
    player.key(Key::Escape);
    assert!(player.is_open(&["login"]) && player.entrance.account.is_none());
}

#[test]
fn a_session_that_ends_goes_back_to_the_characters() {
    let mut player = Player::new();
    player.answer(Ok(Answer::Entered(account())));
    player.key(Key::Enter);
    player.entrance.entered(&mut player.stage);
    player.step();
    // The keys are for the game now.
    assert!(player.is_open(&[]) && player.stage.interface.keyboard() == Keyboard::Game);
    // What a window of the game tells can be put away.
    for key in [Key::Enter, Key::Escape] {
        fail_with(&mut player.stage, "Something is wrong.");
        player.step();
        assert!(player.is_open(&["notice"]));
        assert!(player.stage.interface.texts().any(|text| text == "Something is wrong."));
        assert!(player.key(key).is_none() && player.is_open(&[]));
    }
    player.entrance.over(&mut player.stage, &Over::Link(Ended::Closed), true, false);
    player.step();
    assert!(player.is_open(&["characters"]));
    player.entrance.over(&mut player.stage, &Over::Link(Ended::Refused("Banished.".into())), false, false);
    player.step();
    assert!(player.stage.interface.texts().any(|text| text == "Banished."));
    player.key(Key::Enter);
    let wait = Ended::Wait { text: "Full.".into(), seconds: 1 };
    player.entrance.over(&mut player.stage, &Over::Link(wait), false, false);
    assert!(player.step().is_none() && player.entrance.wake_at().is_some());
    std::thread::sleep(Duration::from_millis(1100));
    assert!(matches!(player.step(), Some(Request::Enter(..))));
}

#[test]
fn who_comes_back_from_a_death_enters_without_choosing_again() {
    let mut player = Player::new();
    player.answer(Ok(Answer::Entered(account())));
    player.key(Key::Down);
    let Some(Request::Enter(_, first)) = player.key(Key::Enter) else { panic!("nobody entered") };
    player.entrance.entered(&mut player.stage);
    player.entrance.come_back();
    assert!(player.step().is_none());
    player.entrance.over(&mut player.stage, &Over::Link(Ended::Closed), true, false);
    player.entrance.come_back();
    let Some(Request::Enter(_, again)) = player.step() else { panic!("nobody came back") };
    assert_eq!(again.character, first.character);
}

#[test]
fn premium_days_are_counted_as_the_player_does() {
    let with = |is_premium, premium_until| Account { is_premium, premium_until, ..account() };
    assert_eq!(premium(&with(true, 1000 + DAY), 1000), ("premium", 1));
    assert_eq!(premium(&with(true, 1001 + DAY), 1000), ("premium", 2));
    assert_eq!(premium(&with(true, 0), 1000), ("endless", 0));
    assert_eq!(premium(&with(false, i64::MIN), 1000), ("free", 0));
}

#[test]
fn who_lost_the_connection_tries_again_until_it_gives_up() {
    let mut player = Player::new();
    player.answer(Ok(Answer::Entered(account())));
    player.key(Key::Enter);
    let silent = || Over::Link(Ended::Silent);
    let mut waits = Vec::new();
    player.entrance.entered(&mut player.stage);
    for time in 0..MOST_RETURNS {
        // What closes before the game began did not send anybody away.
        let why = if time == 3 { Over::Link(Ended::Closed) } else { silent() };
        player.entrance.over(&mut player.stage, &why, false, true);
        let Step::Waiting(at) = player.entrance.step else { panic!("it does not try") };
        waits.push((at - Instant::now()).as_secs_f64().round() as u64);
        player.step();
        assert!(player.stage.interface.texts().any(|text| text.starts_with("The connection was lost. Trying")));
        player.entrance.step = Step::Waiting(Instant::now());
        assert!(matches!(player.step(), Some(Request::Enter(..))));
    }
    assert_eq!(waits, [5, 10, 20, 40, 60, 60, 60, 60, 60, 60]);
    player.entrance.over(&mut player.stage, &silent(), false, false);
    assert_eq!((player.stage.text("notice.about").as_str(), player.entrance.take_return()), ("silent", false));

    // Once it is back, the next time begins from the start, and only if it is still wanted.
    let fall = |player: &mut Player, why: Over, returns: bool| {
        player.entrance.entered(&mut player.stage);
        player.entrance.over(&mut player.stage, &why, false, returns);
        matches!(player.entrance.step, Step::Waiting(_))
    };
    assert!(fall(&mut player, silent(), true));
    player.entrance.entered(&mut player.stage);
    assert!(player.entrance.take_return() && !player.entrance.take_return());
    assert!(!fall(&mut player, silent(), false));
    assert!(!fall(&mut player, Over::Link(Ended::Closed), true), "the server sent it away");
    assert!(!player.entrance.take_return());
    assert!(fall(&mut player, silent(), true));
    player.step();
    player.click("#notice #cancel");
    assert!(player.is_open(&["characters"]) && !player.entrance.take_return());
}
