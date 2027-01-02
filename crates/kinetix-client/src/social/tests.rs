// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window without a server.

use std::rc::Rc;

use kinetix_assets::Appearances;
use kinetix_protocol::{AccountCharacter, Profile, ProfileBase, ProfilePage, TeamRequest};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    game: Game,
    social: Social,
}

fn friend(account: u32, name: &str, group: u8) -> Friend {
    Friend { account, name: name.into(), group, ..Friend::default() }
}

fn rule(group: u8, characters: bool, account: bool, inspection: bool) -> Openness {
    Openness { group, characters, account, inspection }
}

fn account(is_known: bool) -> FriendNews {
    let dorn = AccountCharacter { number: 9, name: "Dorn".into(), is_main: true, ..AccountCharacter::default() };
    FriendNews::Account(FoundAccount { account: 7, is_known, characters: vec![dorn], ..FoundAccount::default() })
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE, MARKS] {
            stage.change(path, Value::Nil);
        }
        let game = Game::new(Rc::new(Appearances::read(&[]).unwrap()));
        Self { stage, game, social: Social::default() }
    }

    fn at(page: &str) -> Self {
        let mut client = Self::new();
        client.stage.change(TAB, page.into());
        client.stage.open_window(WINDOW);
        client.step();
        client
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        self.social.update(&self.game, &mut self.stage)
    }

    fn hear(&mut self, news: FriendNews) -> Vec<Order> {
        self.social.hear(&Message::Friends(Box::new(news)));
        self.step()
    }

    fn choose(&mut self, name: &str, value: impl Into<Value>) -> Vec<Order> {
        self.stage.change(&format!("{CHOICE}.{name}"), value.into());
        self.step()
    }

    fn ask(&mut self, what: &str, account: u32, group: u32) -> Vec<Order> {
        let ask = [("what", what.into()), ("account", account.into()), ("group", group.into())];
        self.choose("ask", Value::map(ask))
    }

    fn names(&self, list: &str) -> Vec<String> {
        let Value::List(rows) = self.stage.value(&format!("{DATA}.{list}")) else { return Vec::new() };
        rows.iter().map(|row| row.get("name").unwrap().to_string()).collect()
    }
}

fn orders(requests: &[FriendRequest]) -> Vec<Order> {
    requests.iter().cloned().map(Order::Friends).collect()
}

#[test]
fn each_page_is_asked_for_when_it_is_seen() {
    let mut client = Client::new();
    client.stage.open_window(WINDOW);
    assert_eq!(client.step(), orders(&[FriendRequest::Friends]));
    assert!(client.step().is_empty());
    assert_eq!(client.choose("tab", INVITATIONS), orders(&[FriendRequest::Invitations, FriendRequest::Blocked]));
    assert!(client.choose("tab", SEARCH).is_empty());
    assert_eq!(client.choose("tab", BADGES), orders(&[FriendRequest::Badges]));
    assert_eq!(client.choose("tab", RULES), orders(&[FriendRequest::Rules]));
}

#[test]
fn the_friends_are_by_name_and_by_group() {
    let mut client = Client::at(FRIENDS);
    client.hear(FriendNews::Friends(vec![friend(1, "dorn", 1), friend(2, "Caio", 3), friend(3, "Ana", 1)]));
    assert_eq!(client.names("friends"), ["Ana", "Caio", "dorn"]);
    client.choose("group", "contacts");
    assert_eq!(client.names("friends"), ["Ana", "dorn"]);
    assert_eq!(client.ask("regroup", 3, 2), orders(&[FriendRequest::Regroup { account: 3, group: 2 }]));
}

#[test]
fn a_friend_is_lost_only_after_a_question() {
    let mut client = Client::at(FRIENDS);
    client.hear(FriendNews::Friends(vec![friend(1, "Dorn", 1)]));
    assert!(client.ask("unfriend", 1, 0).is_empty());
    assert!(client.stage.interface.is_open(QUESTION));
    client.stage.close(QUESTION);
    assert!(client.choose("agreed", true).is_empty());
    client.ask("unfriend", 1, 0);
    assert_eq!(client.choose("agreed", true), orders(&[FriendRequest::Unfriend(1)]));
    assert!(!client.stage.interface.is_open(QUESTION));
    assert!(client.names("friends").is_empty());
}

#[test]
fn an_invitation_is_answered() {
    let mut client = Client::at(INVITATIONS);
    let invitation = |account, is_received| Invitation { account, is_received, ..Invitation::default() };
    client.hear(FriendNews::Invitations(vec![invitation(4, true), invitation(5, false), invitation(6, true)]));
    client.hear(FriendNews::Blocked(vec![Blocked { account: 8, name: "Loud".into(), at: 0 }]));
    assert_eq!(client.stage.number("social.counts.received"), Some(2.0));
    assert_eq!(client.stage.number("social.counts.sent"), Some(1.0));
    assert_eq!(client.names("blocked"), ["Loud"]);
    assert_eq!(client.ask("accept", 4, 3), orders(&[FriendRequest::Accept { account: 4, group: 3 }]));
    assert_eq!(client.ask("decline", 6, 0), orders(&[FriendRequest::Decline(6)]));
    assert_eq!(client.ask("cancel", 5, 0), orders(&[FriendRequest::Cancel(5)]));
    assert_eq!(client.ask("block", 6, 0), orders(&[FriendRequest::Block(6)]));
    assert_eq!(client.ask("unblock", 8, 0), orders(&[FriendRequest::Unblock(8)]));
}

#[test]
fn an_account_is_searched_for_and_invited_once() {
    let mut client = Client::at(SEARCH);
    client.choose("name", "D");
    assert!(client.choose("find", true).is_empty());
    client.choose("name", "Dorn");
    assert_eq!(client.choose("find", true), orders(&[FriendRequest::Search("Dorn".into())]));
    assert_eq!(client.stage.text("social.search.step"), "waiting");
    assert!(client.choose("find", true).is_empty());
    client.hear(account(false));
    assert!(client.stage.is_true("social.search.can-ask"));
    assert_eq!(client.choose("invite", true), orders(&[FriendRequest::Invite(7)]));
    assert!(client.choose("invite", true).is_empty() && client.choose("block", true).is_empty());
    client.hear(account(true));
    assert!(!client.stage.is_true("social.search.can-ask"));
    client.choose("find", true);
    client.hear(FriendNews::NobodyFound);
    assert_eq!(client.stage.text("social.search.step"), "nobody");
}

#[test]
fn a_friend_is_looked_at_and_then_its_character() {
    let mut client = Client::at(FRIENDS);
    assert_eq!(client.choose("account", "Dorn"), orders(&[FriendRequest::Search("Dorn".into())]));
    assert_eq!(client.stage.text(TAB), SEARCH);
    client.hear(account(true));
    client.stage.open_window(cyclopedia::WINDOW);
    client.choose("visit", 9u32);
    assert!(!client.stage.interface.is_open(cyclopedia::WINDOW));
    let pages = [ProfilePage::Base, ProfilePage::Account, ProfilePage::General];
    assert_eq!(client.step(), pages.map(|page| Order::Profile { player: 9, page }));
    let base = ProfileBase { name: "Dorn".into(), ..ProfileBase::default() };
    client.social.hear(&Message::Profile(Box::new(Profile::Base(base))));
    client.step();
    assert_eq!(client.stage.text("cyclopedia.character.name"), "Dorn");
    // Only the character itself sees what it bought and its titles.
    let Value::List(menu) = client.stage.value("cyclopedia.character.menu") else { panic!("no menu") };
    assert_eq!(menu.len(), 5);
    client.choose("back", true);
    assert!(!client.stage.is_true("social.visits") && client.stage.is_true("social.searches"));
    client.choose("visit", 9u32);
    client.stage.open_window(cyclopedia::WINDOW);
    client.step();
    assert!(!client.stage.is_true("social.visits"));
}

#[test]
fn a_badge_is_shown_to_others() {
    let mut client = Client::at(BADGES);
    let badge = |number, is_own| Badge { number, is_own, ..Badge::default() };
    client.hear(FriendNews::Badges(vec![badge(1, true), badge(2, false)]));
    client.choose("badges", "unlocked");
    client.stage.change("social-marks.badges.0.is-shown", true.into());
    let shows = client.step();
    assert_eq!(shows, orders(&[FriendRequest::ShowBadge { number: 1, is_shown: true }]));
    assert!(client.step().is_empty());
}

#[test]
fn what_everyone_sees_cannot_be_kept_from_a_friend() {
    let mut client = Client::at(RULES);
    client.hear(FriendNews::Rules(vec![rule(0, false, true, false), rule(3, true, false, false)]));
    let is = |client: &Client, path: &str| client.stage.is_true(&format!("{MARKS}.rules.{path}"));
    assert!(is(&client, "0.characters") && is(&client, "0.account") && is(&client, "0.account-held"));
    assert!(!is(&client, "1.account-held"));
    client.stage.change("social-marks.rules.0.inspection", true.into());
    assert_eq!(client.step(), orders(&[FriendRequest::SetRule(rule(3, true, true, true))]));
    client.stage.change("social-marks.rules.1.account", false.into());
    assert_eq!(client.step(), orders(&[FriendRequest::SetRule(rule(0, false, false, false))]));
    assert!(!is(&client, "0.account-held"));
}

#[test]
fn the_button_shines_until_the_window_is_seen() {
    let mut client = Client::new();
    client.hear(FriendNews::Invited);
    assert!(client.stage.is_true(SHINES));
    client.stage.open_window(WINDOW);
    client.step();
    client.stage.close(WINDOW);
    client.step();
    assert!(!client.stage.is_true(SHINES));
}

#[test]
fn tab_goes_through_the_pages() {
    let mut client = Client::at(RULES);
    assert!(client.stage.interface.turn(false));
    assert_eq!(client.step(), [Order::Teams(TeamRequest::All)]);
    assert!(client.stage.interface.turn(true));
    client.step();
    assert_eq!(client.stage.text(TAB), RULES);
    client.stage.close(WINDOW);
    assert!(!client.stage.interface.turn(false));
}
