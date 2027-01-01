// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The rewards without a window.

use std::rc::Rc;

use kinetix_protocol::{CalendarDay, CalendarGift, CalendarState, DailyGift, Standing, Streak};

use super::*;
use crate::arguments::Arguments;
use crate::wares::tests::files;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const HOUR: u32 = 3600;

struct Client {
    stage: Stage,
    game: Game,
    rewards: Rewards,
    now: Instant,
}

fn seconds() -> u32 {
    today() as u32
}

fn wall() -> DailyWall {
    let state = Streak::Runs { until: seconds() + 5 * HOUR + 90, jokers: 0 };
    DailyWall { day: 2, state, streak: 30, ..DailyWall::default() }
}

fn calendar() -> Calendar {
    let gift = |amount, is_percent, kind| CalendarGift { amount, is_percent, text: "Something".into(), kind };
    let day = |state, gifts| CalendarDay { state, gifts, ..CalendarDay::default() };
    Calendar {
        experience: 3,
        most_wildcards: 52,
        days: vec![
            day(CalendarState::Taken, vec![gift(35, true, 11)]),
            day(CalendarState::Open, vec![gift(5, false, 2)]),
            CalendarDay { replaces: true, is_today: true, seconds: Some(70), ..day(CalendarState::Open, vec![]) },
            day(CalendarState::Later, vec![gift(1, false, 1); 7]),
        ],
        ..Calendar::default()
    }
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CALENDAR, CHOICE, QUESTION] {
            stage.change(path, Value::Nil);
        }
        let game = Game::new(Rc::new(files(&[])));
        let mut client = Self { stage, game, rewards: Rewards::default(), now: Instant::now() };
        let gift = |amount| vec![DailyGift::Wildcards(amount)];
        let scroll = vec![DailyGift::Thing { id: 1, name: "temple scroll".into(), amount: 1 }];
        let boost = |percent| vec![DailyGift::Experience { minutes: 30, percent }];
        let days = vec![[scroll.clone(), scroll], [boost(25), boost(50)], [gift(1), gift(2)]];
        let gifts = DailyGifts { days, chances: vec![0, 2, 7], streak: 0 };
        client.hear(&Message::Daily(Box::new(DailyNews::Gifts(gifts))));
        client
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let orders = self.rewards.update(self.now, &self.game, &mut self.stage);
        self.stage.update();
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn hear(&mut self, message: &Message) {
        self.rewards.hear(message, self.now);
        assert_eq!(self.step(), []);
    }

    fn open(&mut self, wall: DailyWall) {
        self.hear(&Message::Daily(Box::new(DailyNews::Wall(wall))));
        assert!(self.stage.interface.is_open(WINDOW));
    }

    fn own(&mut self, kind: u8, amount: u64) {
        self.game.state.apply(&Message::Resource { kind, amount }, &|_| false).unwrap();
        assert_eq!(self.step(), []);
    }

    fn choose(&mut self, name: &str, value: impl Into<Value>) -> Vec<Order> {
        self.stage.change(&format!("{CHOICE}.{name}"), value.into());
        self.step()
    }

    fn text(&self, path: &str) -> String {
        self.stage.text(path)
    }

    fn days(&self, path: &str) -> Vec<Value> {
        let Value::List(days) = self.stage.value(path) else { panic!("no days") };
        days.to_vec()
    }
}

fn read(value: &Value, name: &str) -> Value {
    value.get(name).cloned().unwrap_or_default()
}

fn takes(at_shrine: bool) -> Vec<Order> {
    vec![Order::Reward(RewardRequest::Take { at_shrine })]
}

#[test]
fn the_wall_opens_when_the_server_answers() {
    let mut client = Client::new();
    assert_eq!(client.choose("open", true), [Order::Reward(RewardRequest::Open)]);
    assert!(!client.stage.interface.is_open(WINDOW));
    client.open(wall());
    let days = client.days("rewards.days");
    assert_eq!(read(&days[1], "amount"), "25%".into());
    assert_eq!(read(&days[2], "picture"), "wildcards".into());
    assert_eq!([0, 1, 2].map(|day| read(&days[day], "is-open")), [false, false, true].map(Value::from));
    assert_eq!(client.text("rewards.metal"), "bronze");
    assert_eq!(client.text("rewards.keep.time"), "5h 1m");
    assert!(client.text("rewards.bonus").contains("7%"));
    // The same key closes it, and so does the server.
    assert_eq!(client.choose("open", true), []);
    assert!(!client.stage.interface.is_open(WINDOW));
    client.open(wall());
    client.hear(&Message::Daily(Box::new(DailyNews::Closed)));
    assert!(!client.stage.interface.is_open(WINDOW));
}

#[test]
fn premium_accounts_see_what_they_get() {
    let mut client = Client::new();
    let standing = Standing { has_premium: true, ..Standing::default() };
    client.game.state.apply(&Message::Standing(standing), &|_| false).unwrap();
    client.open(wall());
    assert_eq!(read(&client.days("rewards.days")[1], "amount"), "50%".into());
    assert!(client.stage.is_true("rewards.premium"));
}

#[test]
fn a_gift_is_free_at_a_shrine_and_paid_elsewhere() {
    let mut client = Client::new();
    client.open(DailyWall { at_shrine: true, ..wall() });
    assert_eq!(client.choose("take", true), takes(true));
    client.open(wall());
    assert_eq!(client.choose("take", true), []);
    assert_eq!(client.text("reward-question.about"), "no-access");
    // There is nothing to agree with.
    assert_eq!(client.choose("agreed", true), []);
    assert!(!client.stage.interface.is_open(QUESTION));
    client.own(ACCESS, 4);
    assert_eq!(client.choose("take", true), []);
    assert_eq!(client.text("reward-question.about"), "access");
    assert_eq!(client.choose("agreed", true), takes(false));
}

#[test]
fn the_server_may_warn_or_refuse() {
    let mut client = Client::new();
    client.own(ACCESS, 1);
    client.open(DailyWall { answer: DailyAnswer::Asks("Sure?".into()), ..wall() });
    assert_eq!(client.choose("take", true), []);
    assert_eq!(client.text("reward-question.text"), "Sure?");
    assert_eq!(client.choose("agreed", true), []);
    assert_eq!(client.text("reward-question.about"), "last-access");
    assert_eq!(client.choose("agreed", true), takes(false));
    client.open(DailyWall { answer: DailyAnswer::Refused("No.".into()), ..wall() });
    assert_eq!(client.choose("take", true), []);
    assert_eq!(client.choose("agreed", true), []);
    // Before its time there is nothing to take.
    client.open(DailyWall { opens: seconds() + HOUR, at_shrine: true, ..wall() });
    assert_eq!(client.choose("take", true), []);
    assert_eq!(read(&client.days("rewards.days")[2], "is-locked"), true.into());
}

#[test]
fn jokers_that_are_missing_are_told() {
    let mut client = Client::new();
    client.open(DailyWall { state: Streak::Lost { jokers: 5 }, ..wall() });
    assert_eq!(client.text("rewards.needs"), ">3");
    assert!(client.stage.is_true("rewards.needs-more"));
    assert_eq!(client.text("rewards.keep.time"), "Expired");
    client.open(DailyWall { state: Streak::Runs { until: 0, jokers: 2 }, ..wall() });
    client.own(JOKERS, 2);
    assert!(!client.stage.is_true("rewards.needs-more"));
}

#[test]
fn the_past_is_asked_for_once() {
    let mut client = Client::new();
    client.open(wall());
    assert_eq!(client.choose("page", "past"), [Order::Reward(RewardRequest::Past)]);
    assert_eq!(client.step(), []);
    let deed = DailyDeed { at: 9, by_support: true, text: "Claimed.".into(), streak: 3 };
    client.hear(&Message::Daily(Box::new(DailyNews::Past(vec![deed]))));
    assert_eq!(read(&client.days("rewards.past")[0], "streak"), "3".into());
}

#[test]
fn the_button_shines_while_there_is_a_gift() {
    let mut client = Client::new();
    client.hear(&Message::Daily(Box::new(DailyNews::Waiting(true))));
    assert!(client.stage.is_true("rewards.shines"));
}

#[test]
fn the_calendar_asks_before_something_is_lost() {
    let mut client = Client::new();
    client.hear(&Message::Calendar(Box::new(calendar())));
    assert!(client.stage.interface.is_open(MONTH));
    let takes = |day| vec![Order::Reward(RewardRequest::TakeOfCalendar(day))];
    assert_eq!(client.choose("day", 1_u32), takes(1));
    client.own(WILDCARDS, 50);
    assert_eq!(client.choose("day", 1_u32), []);
    assert!(client.text("reward-question.text").contains('3'));
    assert_eq!(client.choose("agreed", true), takes(1));
    assert_eq!(client.choose("day", 2_u32), []);
    assert_eq!(client.text("reward-question.about"), "replaces");
    client.stage.close(QUESTION);
    assert_eq!(client.step(), []);
    // Neither those that were taken nor those of later, nor one that does not exist.
    for day in [0_u32, 3, 9] {
        assert_eq!(client.choose("day", day), []);
        assert!(!client.stage.interface.is_open(QUESTION));
    }
}

#[test]
fn the_calendar_shows_its_days() {
    let mut client = Client::new();
    client.hear(&Message::Calendar(Box::new(calendar())));
    let days = client.days("reward-calendar.days");
    assert_eq!(read(&days[0], "caption"), "December 01".into());
    let Value::List(rows) = read(&days[0], "rows") else { panic!("no gifts") };
    assert_eq!(read(&rows[0], "amount"), "+3.5%".into());
    assert_eq!(read(&days[2], "time"), "0h 1min".into());
    let Value::List(rows) = read(&days[3], "rows") else { panic!("no gifts") };
    assert_eq!(rows.len(), 6);
    assert_eq!(client.text("reward-calendar.experience"), "+3%");
    // The time goes by.
    client.now += Duration::from_secs(30);
    assert_eq!(client.step(), []);
    assert_eq!(read(&client.days("reward-calendar.days")[2], "time"), "0h 0min".into());
}
