// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_bot::{Deal, Step};
use kinetix_protocol::{Container, Item, Kind, NpcTalk, Shop, Speech, Stow, Tile, Ware};

use super::combat::someone;
use super::*;

const HOME: Position = Position { x: 100, y: 100, z: 7 };
const ANA: u32 = 7;
const SWORD: u16 = 50;
const COIN: u16 = 3031;

impl Playing {
    fn in_town() -> Self {
        let mut new = Self::new(None, "en");
        new.agree();
        new.stage.change("bot-route.name", "Any".into());
        new.stage.change("bot-route.asked", "new".into());
        new.step();
        let ana = Tile { at: Position { x: 102, ..HOME }, things: vec![someone(ANA, "Ana", Kind::Npc)] };
        new.hear(Message::Map { center: HOME, tiles: vec![ana] });
        new.tell(Message::Resource { kind: 0, amount: 5_000 });
        new
    }

    /// The bot also listens.
    fn tell(&mut self, message: Message) {
        self.runner.hear(&message);
        self.hear(message);
    }

    fn says(&mut self, text: &str) {
        let speech =
            Speech { mode: 10, who: "Ana".into(), text: text.into(), number: 0, level: 0, at: None, channel: None };
        self.runner.hear(&Message::Speech(speech));
    }

    fn carries(&mut self, things: &[(u16, u32)]) {
        let carried = things.iter().map(|(id, amount)| Carried { id: *id, tier: 0, amount: *amount });
        self.hear(Message::Belongings(carried.collect()));
    }

    fn add(&mut self, kind: &str, text: &str) -> String {
        for (name, value) in [("kind", kind), ("text", text), ("asked", "add")] {
            self.stage.change(&format!("bot-route.{name}"), value.into());
        }
        self.step();
        self.stage.text("bot-route.problem")
    }

    fn hunt(&mut self, route: Vec<Step>) -> Vec<Order> {
        self.runner.hunting.write_for_test(route);
        self.stage.change("layout.bot.hunt.on", true.into());
        self.step()
    }

    fn later(&mut self, time: u64) -> Vec<Order> {
        self.now += Duration::from_millis(time);
        self.step()
    }
}

fn shop() -> Message {
    let ware = |item, asks, pays| Ware { item, fluid: 0, name: "x".into(), weight: 0, asks, pays };
    let wares = vec![ware(POTION, 50, 0), ware(SWORD, 0, 25), ware(COIN, 0, 1)];
    Message::Shop(Box::new(Shop { npc: "Ana".into(), currency: COIN, currency_name: String::new(), wares }))
}

fn say(text: &str) -> Order {
    Order::SayToNpcs(text.into())
}

fn talks() -> Message {
    Message::NpcTalk(NpcTalk { partners: vec![ANA], words: Vec::new() })
}

#[test]
fn the_steps_of_a_town_are_written_beside_who_does_them() {
    let mut playing = Playing::in_town();
    assert_eq!(playing.add("check", ""), "bad-label");
    assert_eq!(playing.add("check", "hunt"), "");
    assert_eq!(playing.add("keep", ""), "no-depot");
    playing.hear(Message::AtHand { stash: true, market: true });
    assert_eq!(playing.add("keep", ""), "");
    for kind in ["sell", "bank", "buy"] {
        assert_eq!(playing.add(kind, ""), "");
    }
    assert_eq!((playing.add("travel", " "), playing.add("travel", "Carlin")), ("bad-place".to_owned(), String::new()));
    let talk = |deal| Step::Talk { at: HOME, npc: "Ana".into(), deal };
    let deals = [Deal::Sell, Deal::Bank, Deal::Buy, Deal::Travel("Carlin".into())].map(talk);
    let first = [Step::Check("hunt".into()), Step::Keep(HOME)];
    assert_eq!(playing.runner.hunting.steps_for_test(), [&first[..], &deals[..]].concat());
    playing.stage.open_window(WINDOW);
    playing.stage.change(PAGE, "hunt".into());
    playing.step();
    for text in ["Check supplies, or go back to: hunt", "Sell the loot to Ana", "Travel to Carlin with Ana"] {
        assert!(playing.texts().contains(text), "{}", playing.texts());
    }
    // Nobody is near any more.
    playing.hear(Message::Map { center: Position { x: 120, ..HOME }, tiles: Vec::new() });
    assert_eq!(playing.add("buy", ""), "no-npc");
}

#[test]
fn it_sells_only_what_it_found_and_buys_what_it_lacks() {
    let mut playing = Playing::in_town();
    playing.carries(&[(POTION, 12), (SWORD, 1), (COIN, 10)]);
    for (name, value) in [("choice", u32::from(POTION)), ("least", 20), ("most", 60)] {
        playing.stage.change(&format!("layout.bot.supply-2.{name}"), value.into());
    }
    playing.hear(Message::Conditions { marks: PROTECTED, taint: 0 });
    let talk = |deal| Step::Talk { at: HOME, npc: "Ana".into(), deal };
    assert_eq!(
        playing.hunt(vec![Step::Walk(HOME), Step::Wait(1), talk(Deal::Sell), talk(Deal::Buy), Step::Wait(9)]),
        []
    );
    playing.carries(&[(POTION, 12), (SWORD, 4), (COIN, 90)]);
    assert_eq!(playing.later(1_100), [Order::Greet(ANA)]);
    assert!(playing.runner.hunting.business.has_hunt());
    playing.tell(talks());
    assert_eq!(playing.later(1_000), [say("trade")]);
    playing.tell(shop());
    assert_eq!(playing.later(250), []);
    let sold = Order::Sell { ware: (SWORD, 0), amount: 3, keeps_worn: true };
    assert_eq!((playing.later(250), playing.later(250)), (vec![sold], vec![]));
    playing.carries(&[(POTION, 12), (SWORD, 1), (COIN, 165)]);
    assert_eq!(playing.later(250), [Order::LeaveNpcs]);
    playing.tell(Message::NpcTalk(NpcTalk::default()));
    assert_eq!(playing.later(250), [Order::Greet(ANA)]);
    playing.tell(talks());
    playing.tell(shop());
    assert_eq!((playing.later(1_000), playing.later(250).len()), (vec![], 1));
    // The server has no room for them, and it does not ask for ever.
    playing.later(4_100);
    assert!(!playing.stage.is_true("layout.bot.hunt.on") && playing.runner.take_warning());
    playing.stage.open_window(WINDOW);
    playing.stage.change(PAGE, "hunt".into());
    playing.step();
    assert!(playing.texts().contains("Stopped: supplies or capacity ran out."), "{}", playing.texts());
}

#[test]
fn the_money_goes_to_the_bank() {
    let mut playing = Playing::in_town();
    playing.tell(Message::Resource { kind: 1, amount: 700 });
    let bank = Step::Talk { at: HOME, npc: "Ana".into(), deal: Deal::Bank };
    assert_eq!(playing.hunt(vec![bank, Step::Wait(9)]), [Order::Greet(ANA)]);
    playing.tell(talks());
    assert_eq!((playing.later(1_000), playing.later(1_000)), (vec![say("deposit all")], vec![]));
    playing.says("Would you really like to deposit 700 gold?");
    assert_eq!((playing.later(250), playing.later(1_000)), (vec![say("yes")], vec![]));
    playing.tell(Message::Resource { kind: 1, amount: 0 });
    assert_eq!(playing.later(250), [Order::LeaveNpcs]);
}

#[test]
fn the_loot_is_stowed_from_the_bag_on_the_back() {
    let mut playing = Playing::in_town();
    playing.carries(&[(SWORD, 1)]);
    playing.hear(Message::AtHand { stash: true, market: true });
    playing.hear(Message::Worn { slot: 3, item: Some(Item { id: 2854, ..Item::default() }) });
    let bag = |window| Container {
        window,
        item: Item { id: 2854, ..Item::default() },
        name: "backpack".into(),
        capacity: 20,
        has_parent: false,
        has_search: false,
        can_change: true,
        has_pages: false,
        total: 2,
        first: 0,
        items: vec![Item { id: SWORD, ..Item::default() }, Item { id: 60, amount: 30, ..Item::default() }],
        filter: 0,
        filters: Vec::new(),
        can_sort: false,
        can_distribute: false,
    };
    playing.hear(Message::Container(Box::new(bag(2))));
    assert_eq!(playing.hunt(vec![Step::Walk(HOME), Step::Wait(1), Step::Keep(HOME), Step::Wait(9)]), []);
    playing.carries(&[(SWORD, 2), (60, 30)]);
    assert_eq!((playing.later(1_100), playing.later(250)), (vec![], vec![Order::CloseContainer(2)]));
    playing.hear(Message::ContainerClosed(2));
    let back = Target { spot: Spot::Worn(3), id: 2854 };
    assert_eq!(playing.later(250), [Order::Use { what: back, window: 0 }]);
    playing.hear(Message::Container(Box::new(bag(0))));
    assert_eq!(playing.later(250), []);
    let thing = |slot, id| Target { spot: Spot::Inside { container: 0, slot }, id };
    // One of the two swords was there before the hunt.
    assert_eq!(playing.later(250), [Order::Stow { what: thing(0, SWORD), how: Stow::Amount(1) }]);
    playing.carries(&[(SWORD, 1), (60, 30)]);
    assert_eq!(playing.later(250), [Order::Stow { what: thing(1, 60), how: Stow::Alike }]);
}

#[test]
fn a_supply_is_chosen_among_what_is_sold_and_what_is_carried() {
    let mut playing = Playing::in_town();
    playing.stage.open_window(WINDOW);
    playing.stage.change(PAGE, "supplies".into());
    playing.step();
    playing.click("supply-row .slot", 1);
    assert!(playing.is_open(chooser::WINDOW));
    playing.stage.change("bot-choice.picked", u32::from(POTION).into());
    playing.step();
    playing.click("supplies-page checkbox", 0);
    let supplies = &playing.runner.choices.hunt.supplies;
    assert_eq!((supplies.rows[1].item, supplies.minds_capacity), (Some(POTION), true));
    playing.step();
    assert!(playing.texts().contains("You carry 12"));
}
