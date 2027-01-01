// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::{Shop, Ware};
use kinetix_script::{ChatCommand, Command};
use kinetix_ui::Key;

use super::*;
use crate::arguments::Arguments;
use crate::settings::Kept;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Talking {
    stage: Stage,
    state: State,
    files: Appearances,
    npcs: Npcs,
    layouts: Layouts,
}

impl Talking {
    fn new(kept: Option<Kept>) -> Self {
        let given = ["--root", PROJECT, "--language", "en"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        stage.change("chat-input.mode", "on".into());
        let mut layouts = Layouts::new(kept);
        layouts.enter("Ana", &mut stage);
        let mut state = State::default();
        for (kind, amount) in [(1, 87), (0, 1_000)] {
            state.apply(&Message::Resource { kind, amount }, &|_| false).unwrap();
        }
        let mut new = Self { stage, state, files: Appearances::read(&[]).unwrap(), npcs: Npcs::default(), layouts };
        new.npcs.open(&mut new.stage, &new.layouts);
        new
    }

    /// As two turns of the client. What was asked of the server comes back.
    fn step(&mut self) -> Vec<Order> {
        let mut orders = Vec::new();
        for _ in 0..2 {
            self.stage.update();
            for request in std::mem::take(&mut self.stage.requests) {
                match request {
                    Command::Game(command) => orders.extend(self.npcs.order_of(command)),
                    Command::Chat(ChatCommand::SayToNpcs(text)) => orders.push(Order::SayToNpcs(text)),
                    _ => {}
                }
            }
            self.npcs.update(&self.state, &self.files, &mut self.stage, &self.layouts);
            self.stage.update();
            self.stage.paint(|_| {});
        }
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn click(&mut self, selector: &str) -> Vec<Order> {
        self.stage.click(selector).unwrap_or_else(|| panic!("{selector} is not there"));
        self.step()
    }

    fn talk(&mut self, words: &[(u8, &str)]) {
        let words = words.iter().map(|(kind, text)| (*kind, (*text).to_owned())).collect();
        self.npcs.hear(&Message::NpcTalk(NpcTalk { partners: vec![7], words }));
        self.step();
    }

    fn trade(&mut self, npc: &str) {
        let ware = |item, name: &str, asks, pays| Ware { item, fluid: 0, name: name.into(), weight: 0, asks, pays };
        let wares = vec![ware(1, "rope", 50, 0), ware(2, "axe", 20, 7), ware(3, "Bag", 2_000, 0)];
        let shop = Shop { npc: npc.into(), currency: 0, currency_name: String::new(), wares };
        self.npcs.hear(&Message::Shop(Box::new(shop)));
        self.npcs.hear(&Message::Goods(vec![(2, 3)]));
        self.step();
    }

    fn names(&self) -> Vec<String> {
        let Value::List(wares) = self.stage.value("shop.wares") else { return Vec::new() };
        let text = |ware: &Value, name: &str| match ware.get(name) {
            Some(Value::Text(text)) => text.clone(),
            _ => String::new(),
        };
        wares.iter().map(|ware| format!("{} {}", text(ware, "name"), text(ware, "state"))).collect()
    }

    fn number(&self, path: &str) -> f64 {
        self.stage.number(path).unwrap_or(f64::NAN)
    }
}

#[test]
fn names_are_joined_until_there_is_no_room() {
    let joined = |names: &[&str]| {
        let names: Vec<_> = names.iter().map(|name| (*name).to_owned()).collect();
        super::joined(&names, "and", "others")
    };
    assert_eq!(joined(&[]), "");
    assert_eq!(joined(&["Rashid"]), "Rashid");
    assert_eq!(joined(&["Rashid", "Lynda"]), "Rashid and Lynda");
    assert_eq!(joined(&["Rashid", "Lynda", "Alesar"]), "Rashid, Lynda and Alesar");
    let long = ["The Lost Thais Guard", "The Oracle", "A Bearded Woman", "A Prisoner"];
    assert_eq!(joined(&long), "The Lost Thais Guard and others");
}

#[test]
fn the_window_follows_the_talk() {
    let mut ana = Talking::new(None);
    ana.step();
    assert!(!ana.stage.interface.is_open(WINDOW));
    ana.talk(&[(7, "yes"), (99, "secret")]);
    assert!(ana.stage.interface.is_open(WINDOW) && ana.stage.interface.area("npc-shop").is_none());
    assert_eq!(ana.stage.text("npc.names"), "Some NPC");
    assert_eq!(ana.click(".word"), [Order::SayToNpcs("yes".into())]);
    // Who writes here is heard by the NPCs.
    ana.stage.change("npc-input.text", "job".into());
    ana.stage.interface.key(Key::Enter, false);
    assert_eq!(ana.step(), [Order::SayToNpcs("job".into())]);
    assert_eq!(ana.stage.text("npc-input.text"), "");
    ana.stage.interface.key(Key::Escape, false);
    assert_eq!(ana.step(), [Order::LeaveNpcs]);
    assert!(!ana.stage.interface.is_open(WINDOW));
    // The server can end it too.
    ana.talk(&[]);
    ana.npcs.hear(&Message::NpcTalk(NpcTalk::default()));
    ana.step();
    assert!(!ana.stage.interface.is_open(WINDOW));
}

#[test]
fn something_is_chosen_and_bought() {
    let mut ana = Talking::new(None);
    ana.talk(&[]);
    ana.trade("Xodet");
    assert_eq!(ana.names(), ["axe ready", "Bag missing", "rope ready"]);
    assert_eq!((ana.number("shop.balance"), ana.number("trade.amount")), (1_087.0, 0.0));
    assert_eq!(ana.click(".go"), []);
    ana.click(".ware");
    assert_eq!((ana.number("trade.amount"), ana.number("shop.most"), ana.number("shop.total")), (1.0, 54.0, 20.0));
    ana.stage.change("trade.amount", 30_u32.into());
    ana.step();
    assert_eq!(ana.number("shop.total"), 600.0);
    ana.click("place-slider .more");
    let asked = Order::Buy { ware: (2, 0), amount: 31, ignores_capacity: false, in_bags: false };
    assert_eq!(ana.click(".go"), [asked]);
    // With less money, as many as it still pays for.
    ana.state.apply(&Message::Resource { kind: 0, amount: 0 }, &|_| false).unwrap();
    ana.step();
    assert_eq!((ana.number("trade.amount"), ana.number("shop.total")), (4.0, 80.0));
    assert_eq!(ana.click(".chosen"), [Order::LookInShop(2, 0)]);
    // The bag is paid too.
    ana.stage.change("layout.shop.in-bags", true.into());
    ana.step();
    assert_eq!((ana.number("trade.amount"), ana.number("shop.total")), (3.0, 80.0));
    ana.npcs.hear(&Message::ShopClosed);
    ana.step();
    assert!(ana.stage.interface.is_open(WINDOW) && ana.stage.value("shop") == Value::Nil);
}

#[test]
fn what_is_carried_is_sold() {
    let mut ana = Talking::new(None);
    ana.trade("Xodet");
    assert_eq!(ana.stage.text("npc.names"), "Xodet");
    ana.click(".selling");
    assert_eq!(ana.names(), ["axe ready"]);
    ana.click(".ware");
    assert_eq!((ana.number("trade.amount"), ana.number("shop.total")), (3.0, 21.0));
    assert_eq!(ana.click(".go"), [Order::Sell { ware: (2, 0), amount: 3, keeps_worn: true }]);
    ana.npcs.hear(&Message::Goods(Vec::new()));
    ana.step();
    assert_eq!((ana.names(), ana.number("trade.amount")), (vec!["axe missing".to_owned()], 0.0));
}

#[test]
fn the_list_is_searched_and_ordered() {
    let mut ana = Talking::new(None);
    ana.trade("Xodet");
    ana.stage.change("layout.shop.buy-order", "price".into());
    ana.step();
    assert_eq!(ana.names(), ["axe ready", "rope ready", "Bag missing"]);
    ana.stage.change("trade.search", " bA".into());
    ana.step();
    assert_eq!(ana.names(), ["Bag missing"]);
    // What is searched does not stay for another NPC, and the order does.
    ana.trade("Hanna");
    assert_eq!(ana.names().len(), 3);
    assert_eq!(ana.stage.text("layout.shop.buy-order"), "price");
}

#[test]
fn a_large_deal_is_asked_first() {
    let mut ana = Talking::new(None);
    ana.trade("Xodet");
    ana.click(".ware");
    // Only what the server counts in piles goes over a hundred, and no file is here to say what does.
    let asked = [("side", "buy".into()), ("number", 2_u32.into()), ("amount", 101_u32.into()), ("fluid", 0_u32.into())];
    ana.stage.change(WARNING, Value::map(asked));
    ana.stage.open_window(WARNING);
    ana.step();
    assert_eq!(ana.click("#trade-warning .no"), []);
    assert!(!ana.stage.interface.is_open(WARNING));
    ana.stage.open_window(WARNING);
    ana.step();
    ana.click("#trade-warning checkbox");
    let bought = Order::Buy { ware: (2, 0), amount: 101, ignores_capacity: false, in_bags: false };
    assert_eq!(ana.click("#trade-warning .yes"), [bought]);
    assert!(ana.stage.is_true("layout.shop.quiet"));
}

#[test]
fn the_choices_and_the_size_stay() {
    let folder = std::env::temp_dir().join(format!("kinetix-npc-{}", std::process::id()));
    let mut ana = Talking::new(Some(Kept::open(Some(folder.clone()))));
    ana.trade("Xodet");
    ana.stage.change("layout.shop.in-bags", true.into());
    let pull = [("right", Value::Number(50.0)), ("up", Value::Number(-10_000.0))];
    ana.stage.change(PULL, Value::map(pull));
    ana.step();
    ana.stage.change(PULL, Value::Nil);
    ana.step();
    assert_eq!((ana.number("npc.width"), ana.number("npc.height")), (415.0, 568.0));
    ana.npcs.close(&mut ana.stage, &ana.layouts);
    assert_eq!(ana.stage.value(OPTIONS), Value::Nil);
    ana.npcs.open(&mut ana.stage, &ana.layouts);
    ana.trade("Xodet");
    assert!(ana.stage.is_true("layout.shop.in-bags") && !ana.stage.is_true("layout.shop.quiet"));
    assert_eq!(ana.number("npc.width"), 415.0);
    drop(std::fs::remove_dir_all(folder));
}
