// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The task board with the real files and without a window.

use std::rc::Rc;

use kinetix_assets::{Appearances, Races};
use kinetix_protocol::{
    Bounty, BountyPlace, RerollClaim, TalismanGift, TaskOfferState, TaskWare, WeeklyDelivery, WeeklyKill,
};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    game: Game,
    tasks: Tasks,
    now: Instant,
}

fn group(name: u8, inside: &[u8]) -> Vec<u8> {
    [&[name << 3 | 2, inside.len() as u8], inside].concat()
}

/// The names as in the files of the game, with the numbers from 1, the difficulty and whether they are hunted.
fn races(all: &[(&str, u8, u8)]) -> Races {
    let race = |(place, (name, difficulty, hunted)): (usize, &(&str, u8, u8))| {
        let number = [8, place as u8 + 1];
        let rest = [32, *difficulty, 56, *hunted];
        group(1, &[&number[..], &group(2, name.as_bytes()), &group(3, &[8, 21]), &rest].concat())
    };
    Races::read(&all.iter().enumerate().flat_map(race).collect::<Vec<_>>()).unwrap()
}

fn bounty(index: u8, stage: BountyStage) -> Bounty {
    Bounty {
        index,
        race: 1,
        required: 300,
        current: 150,
        experience: 5_000,
        elite_experience: 10_000,
        points: 12,
        elite_points: 4,
        dust: 0,
        stage,
        tier: 2,
        is_elite: true,
        is_escalated: false,
        is_beast_complete: false,
    }
}

fn bounties(tasks: Vec<Bounty>) -> Bounties {
    let gift = |level, may_rise| TalismanGift { level, may_rise, price: 5 };
    let open = BountyPlace { is_open: true, wanted: 2, unwanted: 0 };
    Bounties {
        tasks,
        rerolls: 3,
        claim: RerollClaim::Ready,
        difficulty: 1,
        is_elite: false,
        talisman: [gift(0, true), gift(1, false), gift(355, true), gift(0, false)],
        places: vec![open, BountyPlace { is_open: false, wanted: 0, unwanted: 0 }],
        most_rerolls: 10,
    }
}

fn week(is_choosing: bool) -> WeeklyTasks {
    let delivery = |index, owned, is_done| WeeklyDelivery { index, item: 3_031, required: 20, owned, is_done };
    WeeklyTasks {
        any: WeeklyKill { required: 400, current: 40, ..WeeklyKill::default() },
        kills: vec![WeeklyKill { race: 1, required: 80, current: 80, is_beast_complete: true }],
        deliveries: vec![delivery(0, 30, false), delivery(1, 3, false)],
        difficulty: 1,
        hardest: 1,
        is_choosing,
        kill_experience: 900,
        delivery_experience: 800,
        kills_done: 3,
        deliveries_done: 1,
        ends_at: 0,
        has_expansion: false,
        points: 450,
        soulseals: 4,
    }
}

fn asks(request: TaskRequest) -> Vec<Order> {
    vec![Order::Tasks(request)]
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE, tracker::BOUNTY, tracker::WEEK, question::WINDOW, question::PURCHASE] {
            stage.change(path, Value::Nil);
        }
        let mut game = Game::new(Rc::new(Appearances::read(&[]).unwrap()));
        let all = [("dragon", 4, 1), ("hydra", 4, 1), ("Rat", 1, 1), ("Ghost", 3, 0), ("bear", 2, 1), ("Demon", 5, 1)];
        game.races = races(&all);
        Self { stage, game, tasks: Tasks::default(), now: Instant::now() }
    }

    fn opened(page: &str, news: TaskNews) -> Self {
        let mut client = Self::new();
        client.tasks.is_allowed = true;
        client.hear(news);
        client.stage.change(&format!("{CHOICE}.page"), page.into());
        client.stage.open_window(WINDOW);
        let wanted = Page::named(page).request();
        assert_eq!(client.step(), asks(wanted));
        client
    }

    fn earn(&mut self, kind: u8, amount: u64) {
        self.game.state.apply(&Message::Resource { kind, amount }, &|_| false).unwrap();
        assert_eq!(self.step(), []);
    }

    fn hear(&mut self, news: TaskNews) {
        self.tasks.hear(&Message::Tasks(Box::new(news)));
        assert_eq!(self.step(), []);
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let orders = self.tasks.update(self.now, &self.game, &mut self.stage);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn click(&mut self, selector: &str) -> Vec<Order> {
        self.stage.click(selector).unwrap_or_else(|| panic!("nothing matches '{selector}'"));
        self.step()
    }

    fn text(&self, path: &str) -> String {
        self.stage.text(&format!("{DATA}.{path}"))
    }
}

#[test]
fn a_bounty_is_chosen_and_nothing_else_is_asked_before_the_answer() {
    let offered = (0..3).map(|index| bounty(index, BountyStage::Offered)).collect();
    let mut client = Client::opened("bounties", TaskNews::Bounties(bounties(offered)));
    assert_eq!(
        (client.text("bounties.tasks.0.experience"), client.text("bounties.tasks.0.name")),
        ("10000".into(), "Dragon".into())
    );
    assert!(client.stage.is_true("task-board.bounties.tasks.0.has-one"), "no dust was given");
    assert_eq!(client.click(".bounty-select"), asks(TaskRequest::Select(0)));
    assert_eq!(client.click("#reroll"), [], "the answer did not come yet");
    client.hear(TaskNews::Bounties(bounties(vec![bounty(0, BountyStage::Done)])));
    assert_eq!(client.click(".bounty-select"), asks(TaskRequest::ClaimReward));
    client.now += PATIENCE;
    assert_eq!(client.click(".bounty-claim"), asks(TaskRequest::ClaimReroll), "it does not wait forever");
}

#[test]
fn what_is_being_hunted_is_not_lost_without_a_question() {
    let mut client = Client::opened("bounties", TaskNews::Bounties(bounties(vec![bounty(0, BountyStage::Hunted)])));
    assert_eq!(client.click("#reroll"), []);
    assert!(client.stage.interface.is_open(question::WINDOW));
    assert_eq!(client.click("#task-question #no"), []);
    assert!(!client.stage.interface.is_open(question::WINDOW));
    client.click("#reroll");
    assert_eq!(client.click("#task-question #yes"), asks(TaskRequest::Reroll));
}

#[test]
fn the_difficulty_is_sent_only_when_the_player_changes_it() {
    let mut client = Client::opened("bounties", TaskNews::Bounties(bounties(Vec::new())));
    assert_eq!(client.step(), []);
    let elite = TaskRequest::ChooseBounties { difficulty: 1, is_elite: true };
    assert_eq!(client.click(".bounty-is-elite"), asks(elite));
    client.hear(TaskNews::Bounties(Bounties { difficulty: 3, is_elite: true, ..bounties(Vec::new()) }));
    assert_eq!((client.text("bounties.difficulty"), client.step()), ("master".into(), Vec::new()));
}

#[test]
fn the_talisman_tells_what_it_gives_now_and_next() {
    let mut client = Client::opened("bounties", TaskNews::Bounties(bounties(Vec::new())));
    let gift = |client: &Client, part: &str| client.text(&format!("bounties.talisman.{part}"));
    assert_eq!((gift(&client, "0.now"), gift(&client, "0.next")), ("2.5".into(), "3".into()));
    assert_eq!(
        (gift(&client, "3.now"), gift(&client, "1.hint")),
        ("5".into(), "You do not have enough Bounty Points.".into())
    );
    assert!(client.stage.is_true("task-board.bounties.talisman.2.is-full"));
    assert_eq!(client.click(".bounty-gift-rise button"), asks(TaskRequest::Upgrade(0)));
}

#[test]
fn creatures_are_put_in_the_places_and_taken_away() {
    let mut client = Client::opened("bounties", TaskNews::Bounties(bounties(Vec::new())));
    client.earn(POINTS[0], 300);
    client.click("#show-places");
    let names = |client: &Client| (0..5).map(|at| client.text(&format!("places.names.{at}.name"))).collect::<Vec<_>>();
    // Not the easy one, nor the one that is never hunted, nor the one that is already in a place.
    assert_eq!(names(&client), ["Bear", "Demon", "Dragon", "", ""]);
    assert!(!client.stage.is_true("task-board.places.all.0.unwanted.can-press"), "nobody was picked");
    client.stage.point(".task-names table-row");
    assert!(Tasks::key(KeyCode::ArrowDown, &mut client.stage));
    client.step();
    assert!(Tasks::key(KeyCode::ArrowDown, &mut client.stage));
    client.step();
    assert!(client.stage.is_true("task-board.places.names.1.is-picked"));
    let put = TaskRequest::SetPlace { place: 0, race: Some(6), is_wanted: false };
    assert_eq!(client.click(".unwanted button"), asks(put));
    client.hear(TaskNews::Bounties(bounties(Vec::new())));
    let take = TaskRequest::SetPlace { place: 0, race: None, is_wanted: true };
    assert_eq!(client.click("place-creature button"), asks(take));
    client.hear(TaskNews::Bounties(bounties(Vec::new())));
    assert_eq!(client.click(".places-unlock button"), asks(TaskRequest::OpenPlace));
    client.stage.change(&format!("{CHOICE}.filter"), "DRA".into());
    client.step();
    assert_eq!(names(&client)[..2], ["Dragon".to_owned(), String::new()]);
    client.stage.interface.escape();
    client.step();
    assert!(client.stage.interface.is_open(WINDOW), "only the list goes");
    assert_eq!(client.stage.value("task-board.places"), Value::Nil);
}

#[test]
fn things_are_given_away_only_after_the_player_agrees() {
    let mut client = Client::opened("week", TaskNews::Week(week(false)));
    assert_eq!(
        client.text("week.experience"),
        "Each kill task will reward you with 900 XP and each delivery task will reward you with 800 XP."
    );
    assert_eq!(
        (client.text("week.left"), client.text("week.kills.0.name")),
        ("0 hour(s) remaining".into(), "Any Creature".into())
    );
    assert!(
        client.stage.is_true("task-board.week.kills.1.is-done") && !client.stage.is_true("task-board.week.is-ending")
    );
    assert!(client.text("week.sum").contains("3 x 50 (from Kill Tasks)\n+ 1 x 75 (from Delivery Tasks)\nx 2"));
    assert_eq!(client.click(".week-deliver"), []);
    assert_eq!(client.click("#task-question #yes"), asks(TaskRequest::Deliver(0)));
}

#[test]
fn a_new_week_begins_with_its_difficulty() {
    let mut client = Client::opened("week", TaskNews::Week(week(true)));
    assert!(client.stage.is_true("task-board.week.has-results"));
    assert!(client.stage.is_true("task-board.week.difficulties.2.is-locked"), "the character is too low");
    assert_eq!(client.click(".week-choosing button"), asks(TaskRequest::ChooseWeek(0)));
}

#[test]
fn the_shop_asks_before_the_points_are_spent() {
    let offer =
        |ware, name: &str, price, state| TaskOffer { ware, name: name.into(), words: String::new(), price, state };
    let offers = vec![
        offer(TaskWare::Mount(34), "void walker", 900, TaskOfferState::Ready),
        offer(TaskWare::ElitePromotionPoint { bought: 4 }, "", 40, TaskOfferState::Ready),
        offer(TaskWare::PromotionPoint { bought: 50 }, "", 40, TaskOfferState::Owned),
    ];
    let mut client = Client::opened("shop", TaskNews::Shop(offers));
    client.earn(POINTS[1], 1_000);
    assert_eq!((client.text("offers.0.title"), client.text("offers.0.sort")), ("Void Walker".into(), "mount".into()));
    assert!(client.stage.is_true("task-board.offers.0.can-buy"));
    assert!(!client.stage.is_true("task-board.offers.1.can-buy"), "these are other points");
    assert!(client.text("offers.1.words").ends_with("Already purchased 3 / 50."));
    assert!(client.text("offers.2.words").ends_with("Already purchased 50 / 50."));
    assert_eq!(client.click(".shop-deed button"), []);
    assert_eq!(client.stage.text("task-purchase.price"), "900");
    assert_eq!(client.click("#task-purchase #buy"), asks(TaskRequest::Buy(0)));
}

#[test]
fn beginners_are_told_why_there_is_no_task_board() {
    let mut client = Client::new();
    client.stage.open_window(WINDOW);
    assert_eq!(client.step(), []);
    client.step();
    assert!(!client.stage.interface.is_open(WINDOW) && client.stage.interface.is_open(question::WINDOW));
}

#[test]
fn the_tasks_are_at_the_side_and_open_their_page() {
    let mut client = Client::new();
    client.tasks.is_allowed = true;
    client.stage.open_window(tracker::WINDOW);
    client.hear(TaskNews::Bounties(bounties(vec![bounty(0, BountyStage::Offered)])));
    assert_eq!(client.stage.text("kill-tracker.bounty.name"), "Inactive");
    client.hear(TaskNews::Bounties(bounties(vec![bounty(0, BountyStage::Hunted)])));
    assert_eq!(
        (client.stage.text("kill-tracker.bounty.name"), client.stage.number("kill-tracker.bounty.percent")),
        ("Dragon".into(), Some(50.0))
    );
    client.hear(TaskNews::Week(week(false)));
    assert_eq!(
        (client.stage.text("kill-tracker.week.0.name"), client.stage.text("kill-tracker.week.1.state")),
        ("Any Creature".into(), "done".into())
    );
    client.hear(TaskNews::Week(week(true)));
    assert_eq!(
        (client.stage.text("kill-tracker.week.0.name"), client.stage.text("kill-tracker.week.0.state")),
        ("Expired".into(), "expired".into())
    );
    client.stage.point("#kill-tracker .hunted-prey");
    client.stage.interface.wheel(-20.0);
    client.step();
    assert_eq!(client.click(".of-week"), asks(TaskRequest::ShowWeek));
    assert_eq!(client.stage.text("task-choice.page"), "week");
}
