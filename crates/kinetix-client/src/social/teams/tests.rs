// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The two pages without a server and without the files of the game.

use std::rc::Rc;

use kinetix_assets::{Appearances, QuestNames};
use kinetix_protocol::TeamMember;

use super::*;
use crate::arguments::Arguments;
use crate::clock;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const ROWS: &str = "teams.join.rows";

struct Client {
    stage: Stage,
    game: Game,
    teams: Teams,
    page: &'static str,
}

fn team(leader: u32, name: &str, status: TeamStatus, terms: TeamTerms) -> ListedTeam {
    ListedTeam { leader, name: name.into(), terms, status }
}

fn member(character: u32, name: &str, vocation: u8, status: TeamStatus) -> TeamMember {
    TeamMember { character, name: name.into(), level: 60, vocation, status }
}

impl Client {
    fn at(page: &'static str) -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE] {
            stage.change(path, Value::Nil);
        }
        let mut game = Game::new(Rc::new(Appearances::read(&[]).unwrap()));
        game.quests = QuestNames::read(&[50, 7, 8, 9, 18, 3, b'O', b'n', b'e']).unwrap();
        Self { stage, game, teams: Teams::default(), page }
    }

    fn step(&mut self) -> Vec<TeamRequest> {
        self.teams.update(self.page, &self.game, &mut self.stage)
    }

    fn hear(&mut self, news: TeamNews) -> Vec<TeamRequest> {
        self.teams.hear(&Message::Teams(Box::new(news)));
        self.step()
    }

    fn choose(&mut self, name: &str, value: impl Into<Value>) -> Vec<TeamRequest> {
        self.stage.change(&format!("{CHOICE}.{name}"), value.into());
        self.step()
    }

    fn ask(&mut self, what: &str, number: u32) -> Vec<TeamRequest> {
        self.choose("ask", Value::map([("what", what.into()), ("number", number.into())]))
    }

    fn all(&self, list: &str, name: &str) -> Vec<String> {
        let Value::List(rows) = self.stage.value(list) else { return Vec::new() };
        rows.iter().map(|row| row.get(name).map(ToString::to_string).unwrap_or_default()).collect()
    }
}

#[test]
fn each_page_asks_when_it_is_seen_and_the_choices_stay() {
    let mut client = Client::at(JOIN);
    assert_eq!(client.step(), [TeamRequest::All]);
    assert!(client.step().is_empty());
    client.choose("join.search", "dragon");
    client.page = ASSEMBLE;
    assert_eq!(client.step(), [TeamRequest::Own]);
    client.page = "friends";
    assert!(client.step().is_empty());
    assert_eq!(client.stage.value(CHOICE), Value::Nil);
    client.page = JOIN;
    assert_eq!(client.step(), [TeamRequest::All]);
    assert_eq!(client.stage.text("team-choice.join.search"), "dragon");
    client.teams.leave(&mut client.stage);
    client.step();
    assert_eq!(client.stage.text("team-choice.join.search"), "dragon");
    assert_eq!(client.choose("refresh", true), [TeamRequest::All]);
}

#[test]
fn the_teams_are_in_order_and_filtered() {
    let mut client = Client::at(JOIN);
    client.step();
    let quest = TeamTerms { goal: TeamGoal::Quest(9), levels: (50, 100), vocations: 2, ..TeamTerms::default() };
    let other = TeamTerms { size: Some(5), places: Some(2), ..TeamTerms::default() };
    let own = TeamStatus::Pending;
    client.hear(TeamNews::Listed(vec![
        team(1, "Bob", TeamStatus::Outside, other),
        team(2, "Ana", TeamStatus::Outside, other),
        team(3, "Caio", TeamStatus::Rejected, quest),
        team(4, "Dorn", own, quest),
    ]));
    assert_eq!(client.all(ROWS, "leader"), ["Dorn", "Caio", "Ana", "Bob"]);
    assert_eq!(client.all(ROWS, "name"), ["One", "One", "-- unspecified --", "-- unspecified --"]);
    assert_eq!(client.all(ROWS, "levels"), ["50-100", "50-100", "Any", "Any"]);
    assert_eq!(client.all(ROWS, "size"), ["0", "0", "2/5", "2/5"]);
    assert_eq!(client.all(ROWS, "vocations"), ["Knight", "Knight", "All Vocations", "All Vocations"]);
    assert_eq!(client.all(ROWS, "can-edit"), ["true", "false", "true", "true"]);
    let mut leaders = |name: &str, value: Value| {
        let before = client.stage.value(&format!("{CHOICE}.{name}"));
        client.choose(name, value);
        let leaders = client.all(ROWS, "leader").join(" ");
        client.choose(name, before);
        leaders
    };
    assert_eq!(leaders("join.level", "40".into()), "Ana Bob");
    assert_eq!(leaders("join.level", "4x0".into()), "Ana Bob");
    assert_eq!(leaders("join.vocations.druid", true.into()), "Ana Bob");
    assert_eq!(leaders("join.search", "QUEST dorn".into()), "Dorn");
    assert_eq!(leaders("join.kinds.quest", false.into()), "Ana Bob");
    assert_eq!(leaders("join.least", "3".into()), "Ana Bob", "the size is enough, also when few are in it");
    assert_eq!(leaders("join.most", "1".into()), "Dorn Caio");
}

#[test]
fn a_time_is_looked_for_until_some_time_later() {
    let mut client = Client::at(JOIN);
    client.step();
    let at = clock::next_at(20, 15, clock::now()).unwrap();
    let starts = |starts| TeamTerms { starts, ..TeamTerms::default() };
    client.hear(TeamNews::Listed(vec![
        team(1, "Now", TeamStatus::Outside, starts(None)),
        team(2, "Same", TeamStatus::Outside, starts(Some(at))),
        team(3, "Later", TeamStatus::Outside, starts(Some(at + 1800))),
    ]));
    client.choose("join.hour", "20");
    assert_eq!(client.all(ROWS, "leader").len(), 3, "an hour alone is no time");
    client.choose("join.minute", "15");
    assert_eq!(client.all(ROWS, "leader"), ["Same"]);
    client.choose("join.later", "30");
    assert_eq!(client.all(ROWS, "leader"), ["Same", "Later"]);
    client.choose("join.start", "now");
    assert_eq!(client.all(ROWS, "leader"), ["Now"]);
}

#[test]
fn a_team_is_joined_and_left() {
    let mut client = Client::at(JOIN);
    client.step();
    client.hear(TeamNews::Listed(vec![team(1, "Bob", TeamStatus::Outside, TeamTerms::default())]));
    assert_eq!(client.ask("join", 1), [TeamRequest::Join(1)]);
    assert_eq!(client.all(ROWS, "status"), ["pending"]);
    client.hear(TeamNews::TooOften);
    assert_eq!(client.ask("leave", 1), [TeamRequest::Leave(1)]);
    assert_eq!(client.all(ROWS, "status"), ["outside"]);
    assert!(client.ask("join", 7).is_empty());
    assert!(client.ask("accept", 1).is_empty(), "the player leads nothing");
}

#[test]
fn a_team_is_listed_with_what_was_written() {
    let mut client = Client::at(ASSEMBLE);
    client.step();
    assert_eq!(client.all("teams.goals", "title"), ["Boss", "Hunt", "Other", "Quest", "Quest"]);
    assert!(client.choose("list", true).is_empty(), "nothing was chosen to do");
    client.choose("assemble.search", "one");
    assert_eq!(client.all("teams.goals", "name"), ["One"]);
    client.choose("assemble.chosen", 4);
    client.choose("assemble.free", "3");
    let every = TeamTerms { vocations: 0b11_1110, goal: TeamGoal::Quest(9), ..TeamTerms::default() };
    let terms = TeamTerms { size: Some(4), places: Some(3), ..every };
    assert_eq!(client.choose("list", true), [TeamRequest::List { terms, brings_party: false }]);
    client.choose("assemble.free", "");
    client.choose("assemble.size", "5");
    let terms = TeamTerms { size: Some(5), places: Some(4), ..every };
    assert_eq!(client.choose("list", true), [TeamRequest::List { terms, brings_party: false }]);
}

#[test]
fn what_is_wrong_is_told_all_at_once() {
    let mut client = Client::at(ASSEMBLE);
    client.step();
    client.choose("assemble.chosen", 0);
    for (name, value) in [("least", "9"), ("most", "8"), ("size", "2"), ("free", "2"), ("start", "chosen")] {
        client.choose(&format!("assemble.{name}"), value);
    }
    assert!(client.choose("list", true).is_empty());
    assert_eq!(client.stage.text("notice.text").lines().count(), 3);
    assert!(client.stage.interface.is_open("notice"));
    assert!(client.stage.interface.texts().all(|text| !text.contains("notice.")));
}

#[test]
fn the_own_team_fills_the_fields_only_when_it_changed() {
    let mut client = Client::at(ASSEMBLE);
    client.step();
    let at = clock::next_at(21, 30, clock::now()).unwrap();
    let terms = TeamTerms { levels: (8, 0), size: Some(5), places: Some(2), starts: Some(at), ..TeamTerms::default() };
    let members = vec![
        member(1, "Dorn", 1, TeamStatus::Accepted),
        member(2, "Caio", 14, TeamStatus::Pending),
        member(3, "Ana", 11, TeamStatus::Accepted),
    ];
    let own = OwnTeam { terms, members };
    client.hear(TeamNews::Own(Some(own.clone())));
    let fields = ["least", "most", "size", "free", "start", "hour", "minute"];
    let shown = fields.map(|name| client.stage.text(&format!("{SETTINGS}.{name}")));
    assert_eq!(shown, ["8", "", "5", "2", "chosen", "21", "30"]);
    assert_eq!(client.all("teams.assemble.members", "name"), ["Caio", "Ana", "Dorn"]);
    assert_eq!(client.all("teams.assemble.members", "vocation"), ["Druid", "Knight", "Knight"]);
    let counts = ["counts.knight", "counts.druid", "others", "accepted", "pending"];
    let counts = counts.map(|name| client.stage.text(&format!("teams.assemble.{name}")));
    assert_eq!(counts, ["2", "0", "1", "2", "1"]);
    client.choose("assemble.most", "90");
    client.hear(TeamNews::Own(Some(own)));
    assert_eq!(client.stage.text("team-choice.assemble.most"), "90", "the same team changes nothing that was written");
    let judged = TeamRequest::Judge { character: 2, status: TeamStatus::Accepted };
    assert_eq!(client.ask("accept", 2), [judged]);
    assert_eq!(client.stage.text("teams.assemble.accepted"), "3");
    let changed = TeamTerms { levels: (8, 90), vocations: 0b11_1110, ..terms };
    assert_eq!(client.choose("list", true), [TeamRequest::List { terms: changed, brings_party: false }]);
    assert_eq!(client.choose("unlist", true), [TeamRequest::Unlist]);
    client.hear(TeamNews::Own(None));
    assert!(client.choose("unlist", true).is_empty());
}
