// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::{Measure, Ranked};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    ranks: Ranks,
}

fn answer() -> Highscores {
    let row = |rank, name: &str, vocation| Ranked {
        rank,
        name: name.into(),
        vocation,
        level: 80,
        is_own: name == "Ana",
        points: 9_876_543,
        ..Ranked::default()
    };
    Highscores {
        worlds: vec!["Nova".into()],
        world: "Nova".into(),
        kinds: vec![1],
        protection: -1,
        vocations: vec![(-1, "(all)".into()), (1, "Knight".into()), (77, "Bard".into())],
        vocation: -1,
        categories: vec![(0, "Experience Points".into()), (8, "Magic Level".into()), (99, "Cooking".into())],
        category: 0,
        page: 2,
        pages: 3,
        rows: vec![row(21, "Ana", 11), row(22, "Dorn", 200)],
        chosen: Some(0),
        measure: Measure::Points,
        made_at: 1_000,
        ..Highscores::default()
    }
}

impl Client {
    fn new(language: &str) -> Self {
        let given = ["--root", PROJECT, "--language", language, "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE] {
            stage.change(path, Value::Nil);
        }
        Self { stage, ranks: Ranks::default() }
    }

    fn step(&mut self) -> Option<Order> {
        self.stage.update();
        let order = self.ranks.update(1_090, &mut self.stage);
        self.stage.update();
        order
    }

    fn open() -> Self {
        let mut client = Self::new("en");
        client.stage.open_window(WINDOW);
        assert_eq!(client.step(), Some(Order::Highscores(first())));
        client.ranks.hear(&Message::Highscores(Some(Box::new(answer()))));
        assert_eq!(client.step(), None);
        client
    }

    fn turn(&mut self, to: &str) -> Option<HighscoreRequest> {
        self.stage.change(&format!("{CHOICE}.turn"), to.into());
        match self.step() {
            Some(Order::Highscores(request)) => Some(request),
            None => None,
            other => panic!("{other:?}"),
        }
    }

    fn shown(&self, path: &str) -> String {
        self.stage.text(&format!("{DATA}.{path}"))
    }
}

#[test]
fn a_page_is_shown_as_it_was_answered() {
    let mut client = Client::new("en");
    assert_eq!(client.step(), None, "nothing is asked for while the window is closed");
    client = Client::open();
    assert!(client.stage.is_true("highscores.has-any") && !client.stage.is_true("highscores.is-waiting"));
    assert_eq!(client.shown("rows.0.vocation"), "Elite Knight");
    assert_eq!(client.shown("rows.1.vocation"), "", "one that is not known");
    assert_eq!(client.shown("rows.0.points"), "9,876,543");
    assert!(client.stage.is_true("highscores.rows.0.is-chosen") && !client.stage.is_true("highscores.rows.1.is-own"));
    assert_eq!(client.shown("made"), "Last Update: 2 minutes ago");
    assert_eq!(client.stage.text("highscore-choice.vocation"), "(all)");
    assert!(client.stage.is_true("highscore-choice.kinds.optional"));
    assert!(!client.stage.is_true("highscore-choice.kinds.open"));
}

#[test]
fn what_the_player_chose_is_asked_for() {
    let mut client = Client::open();
    for (name, value) in [("vocation", "Bard"), ("category", "Magic Level"), ("world", ""), ("protection", "protected")]
    {
        client.stage.change(&format!("{CHOICE}.{name}"), value.into());
    }
    client.stage.change("highscore-choice.kinds.retro-hardcore", true.into());
    let asked = HighscoreRequest {
        page: Some(1),
        category: 8,
        vocation: 77,
        world: String::new(),
        kinds: vec![1, 4],
        protection: 1,
        rows: 20,
    };
    assert_eq!(client.turn("submit"), Some(asked.clone()));
    assert!(client.stage.is_true("highscores.is-waiting") && client.stage.is_true("highscores.is-last"));
    assert_eq!(client.turn("more"), None, "one thing at a time");
    client.ranks.hear(&Message::Highscores(Some(Box::new(answer()))));
    client.step();
    assert_eq!(client.stage.text("highscore-choice.category"), "Experience Points", "as it was answered");
}

#[test]
fn pages_turn_and_the_own_rank_is_found() {
    let pages = [("first", 1), ("less", 1), ("more", 3), ("last", 3)];
    for (turn, page) in pages {
        assert_eq!(Client::open().turn(turn).unwrap().page, Some(page), "{turn}");
    }
    let own = Client::open().turn("own").unwrap();
    assert_eq!((own.page, own.kinds, own.world.as_str()), (None, vec![], "Nova"));
}

#[test]
fn without_an_answer_there_is_nothing_to_see() {
    let mut client = Client::open();
    client.ranks.hear(&Message::Highscores(None));
    client.step();
    assert!(!client.stage.is_true("highscores.has-any"));
    client.ranks.close(&mut client.stage);
    assert_eq!(client.stage.value(DATA), Value::Nil);
}

#[test]
fn names_follow_the_language() {
    let mut client = Client::new("pt");
    client.stage.open_window(WINDOW);
    client.step();
    client.ranks.hear(&Message::Highscores(Some(Box::new(answer()))));
    client.step();
    assert_eq!(client.shown("categories.1"), "Nível de magia");
    assert_eq!(client.shown("categories.2"), "Cooking", "the name that the server gives it");
    client.stage.change("highscore-choice.category", "Nível de magia".into());
    assert_eq!(client.turn("submit").unwrap().category, 8);
}
