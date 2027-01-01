// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The forge with the real files and without a window.

use std::rc::Rc;
use std::time::Duration;

use kinetix_protocol::{ForgeDeed, ForgeLuck, ForgePair, ForgePrices, ForgeResult, ForgeThing};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    game: Game,
    forge: Forge,
    now: Instant,
}

fn thing(id: u16, tier: u8, amount: u16) -> ForgeThing {
    ForgeThing { id, tier, amount }
}

/// The class of these things is not known here: their prices are those of class 0.
fn prices() -> Message {
    let classes = vec![(0, vec![(0, 1_000), (1, 2_000)])];
    let (converged_fusions, converged_transfers) = (vec![(1, 7_000)], vec![(1, 8_000)]);
    let prices = ForgePrices { classes, cores: vec![(1, 2)], converged_fusions, converged_transfers, level: 0 };
    Message::Forge(Box::new(ForgeNews::Prices(prices)))
}

fn stock() -> Message {
    let stock = ForgeStock {
        fusions: vec![vec![thing(10, 0, 2)], vec![thing(11, 1, 3)]],
        converged_fusions: vec![vec![thing(11, 1, 3), thing(12, 1, 1), thing(13, 0, 1)]],
        transfers: vec![ForgePair {
            givers: vec![thing(11, 2, 1)],
            takers: vec![thing(11, 0, 1), thing(12, 0, 1), thing(13, 0, 2)],
        }],
        ..ForgeStock::default()
    };
    Message::Forge(Box::new(ForgeNews::Stock(stock)))
}

fn result(luck: ForgeLuck, worked: bool) -> Message {
    let result = ForgeResult { worked, before: (10, 0), after: (10, 1), luck, ..ForgeResult::default() };
    Message::Forge(Box::new(ForgeNews::Result(result)))
}

fn asks(request: ForgeRequest) -> Vec<Order> {
    vec![Order::Forge(request)]
}

impl Client {
    fn new(gold: u64, dust: u64, slivers: u64, cores: u64) -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE, result::WINDOW] {
            stage.change(path, Value::Nil);
        }
        let mut game = Game::new(Rc::new(Appearances::read(&[]).unwrap()));
        for (kind, amount) in [(1, gold), (DUST, dust), (SLIVERS, slivers), (CORES, cores)] {
            game.state.apply(&Message::Resource { kind, amount }, &|_| false).unwrap();
        }
        let mut client = Self { stage, game, forge: Forge::default(), now: Instant::now() };
        assert_eq!(client.hear(&prices()), []);
        client
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let orders = self.forge.update(self.now, &self.game, &mut self.stage);
        self.stage.update();
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn hear(&mut self, message: &Message) -> Vec<Order> {
        self.forge.hear(message);
        self.step()
    }

    fn click(&mut self, selector: &str) -> Vec<Order> {
        self.stage.click(selector).unwrap();
        self.step()
    }

    fn choose(&mut self, name: &str, value: impl Into<Value>) -> Vec<Order> {
        self.stage.change(&choice(name), value.into());
        self.step()
    }

    fn wait(&mut self, milliseconds: u64) {
        self.now += Duration::from_millis(milliseconds);
        assert_eq!(self.step(), []);
    }

    fn words(&mut self, selector: &str) -> String {
        self.stage.point(selector).unwrap();
        self.step();
        self.stage.text("forge.words")
    }
}

#[test]
fn two_things_of_the_same_type_are_fused() {
    let mut client = Client::new(5_000, 100, 0, 1);
    client.hear(&stock());
    assert!(client.stage.interface.is_open(WINDOW));
    assert_eq!(client.choose("first", 0), []);
    assert_eq!(client.stage.text("forge.fusion.count"), "1/1", "the other one is chosen by itself");
    assert_eq!(client.stage.number("forge.fusion.gold.amount"), Some(1_000.0));
    assert!(client.stage.is_true("forge.fusion.result.is-shadow"));
    client.choose("luck", true);
    assert_eq!(client.stage.number("forge.fusion.luck"), Some(65.0));
    client.choose("safety", true);
    assert!(!client.stage.is_true("forge.fusion.for-safety"), "the only core is taken");
    let fusion = ForgeRequest::Fuse { first: 10, tier: 0, second: 10, for_luck: true, for_safety: false };
    assert_eq!(client.click("#forge .forge-button"), asks(fusion));
    assert_eq!(client.stage.value("forge.fusion.first"), Value::Nil);
    assert_eq!(client.choose("act", "fuse"), [], "nothing is chosen any longer");
}

#[test]
fn what_cannot_be_paid_is_not_asked() {
    for (gold, dust) in [(999, 100), (1_000, 99)] {
        let mut client = Client::new(gold, dust, 0, 0);
        client.hear(&stock());
        client.choose("first", 0);
        assert!(!client.stage.is_true("forge.fusion.can-act"));
        assert_eq!(client.choose("act", "fuse"), []);
    }
}

#[test]
fn a_convergence_takes_other_things_of_the_same_tier() {
    let mut client = Client::new(7_000, 130, 0, 0);
    client.hear(&stock());
    client.choose("fusion-converges", true);
    client.choose("first", 1);
    let seconds = client.stage.value("forge.fusion.seconds");
    let Value::List(seconds) = seconds else { panic!("no list") };
    assert_eq!(seconds.len(), 1, "the one of another tier, and the only one of its type, do not count");
    assert_eq!(client.stage.value("forge.fusion.second"), Value::Nil, "the player chooses it");
    client.choose("second", 0);
    let fusion = ForgeRequest::FuseByConvergence { first: 12, tier: 1, second: 11 };
    assert_eq!(client.choose("act", "fuse"), asks(fusion));
}

#[test]
fn a_tier_goes_to_something_of_another_type() {
    let mut client = Client::new(2_000, 100, 0, 2);
    client.hear(&stock());
    client.click("#forge tabs .icon.transfer");
    client.choose("from", 0);
    assert_eq!(client.stage.number("forge.transfer.cores.amount"), Some(2.0));
    assert_eq!(client.stage.number("forge.transfer.takers.0.look.id"), Some(12.0));
    client.choose("to", 1);
    assert_eq!(client.stage.number("forge.transfer.to.tier"), Some(1.0));
    let transfer = ForgeRequest::Transfer { converges: false, from: 11, tier: 2, to: 13 };
    assert_eq!(client.choose("act", "transfer"), asks(transfer));
}

#[test]
fn away_from_the_forge_only_conversions_are_done() {
    let mut client = Client::new(9_000, 60, 49, 2);
    client.stage.open_window(WINDOW);
    client.step();
    assert!(client.stage.is_true("forge.is-away"));
    assert!(!client.stage.is_true("forge.fusion.can-have-luck"));
    assert_eq!(client.words("#forge .over-act"), "This is only done at the Exaltation Forge.");
    assert!(client.words("#forge .over-dust").ends_with("\nGo to the Exaltation Forge to do a fusion."));
    client.click("#forge tabs .icon.conversion");
    assert_eq!(client.stage.number("forge.conversion.now"), Some(100.0));
    assert_eq!(client.words("#forge .over-core-act"), "You do not have enough slivers to make an exalted core.");
    assert_eq!(client.choose("act", "core"), []);
    assert_eq!(client.choose("act", "slivers"), asks(ForgeRequest::MakeSlivers));
    assert_eq!(client.choose("act", "limit"), asks(ForgeRequest::RaiseLimit));
}

#[test]
fn the_past_is_asked_page_by_page() {
    let mut client = Client::new(0, 0, 0, 0);
    client.hear(&stock());
    assert_eq!(client.click("#forge tabs .icon.history"), asks(ForgeRequest::Past(0)));
    let text = "Successful <br><br>Fusion partners:<ul> <li>First item: a <b>sword</b>, tier 1</li></ul><broken";
    let deeds = vec![ForgeDeed { at: 9, kind: 3, text: text.into(), was_lucky: false }];
    client.hear(&Message::Forge(Box::new(ForgeNews::Past(ForgePast { page: 0, pages: 2, deeds }))));
    let text = client.stage.text("forge.past.rows.0.text");
    assert_eq!(text, "Successful\nFusion partners:\n• First item: a sword, tier 1");
    assert_eq!(client.stage.text("forge.past.rows.0.work"), "converged-fusion");
    assert_eq!(client.choose("act", "before"), []);
    assert_eq!(client.choose("act", "more"), asks(ForgeRequest::Past(1)));
}

#[test]
fn what_is_chosen_stays_while_it_is_there_and_goes_when_the_forge_closes() {
    let mut client = Client::new(9_000, 200, 0, 0);
    client.hear(&stock());
    client.choose("first", 1);
    client.hear(&stock());
    assert_eq!(client.stage.number("forge.fusion.first.id"), Some(11.0));
    client.hear(&Message::Forge(Box::new(ForgeNews::Closed)));
    assert!(!client.stage.interface.is_open(WINDOW));
    client.stage.open_window(WINDOW);
    client.step();
    assert_eq!(client.stage.value("forge.fusion.first"), Value::Nil);
}

#[test]
fn what_came_of_it_is_told_slowly_and_then_what_luck_gave() {
    let mut client = Client::new(5_000, 100, 0, 1);
    client.hear(&stock());
    client.choose("first", 0);
    client.choose("act", "fuse");
    client.hear(&result(ForgeLuck::GoldKept, true));
    assert!(client.stage.interface.is_open(result::WINDOW));
    client.choose("go-on", true);
    assert!(client.stage.interface.is_open(result::WINDOW), "it is not over yet");
    client.wait(3_400);
    assert_eq!(client.stage.value("forge-result.first"), Value::Nil);
    assert_eq!(client.stage.text("forge-result.second.cover"), "#ffffff");
    client.wait(1_100);
    assert!(client.stage.is_true("forge-result.has-ended"));
    client.click("#go-on");
    assert_eq!(client.stage.text("forge-result.gift-words"), "Amazing! The 1,000 gold of the fusion was not used up.");
    client.click("#go-on");
    assert!(!client.stage.interface.is_open(result::WINDOW));
}

#[test]
fn a_fusion_that_fails_keeps_the_first() {
    let mut client = Client::new(0, 0, 0, 0);
    client.hear(&result(ForgeLuck::None, false));
    client.wait(3_450);
    assert_eq!(client.stage.value("forge-result.second"), Value::Nil);
    client.wait(1_100);
    assert_eq!(client.stage.text("forge-result.before"), "fusion-failed");
    client.click("#go-on");
    assert!(!client.stage.interface.is_open(result::WINDOW));
    client.wait(10);
    assert_eq!(client.forge.wake_at(), None);
}
