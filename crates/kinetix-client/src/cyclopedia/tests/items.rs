// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::{Item, MarketPrice, Seen};

use super::*;
use crate::loot::Loot;
use crate::wares::tests::{files, market};

const SWORD: u16 = 7;
const WALL: u16 = 8;

impl Client {
    /// A sword that Al buys for 9 and Bo sells for 60, a wall, and a thing without a page.
    fn with_items() -> Self {
        let mut client = Self::new();
        let page = |id: u8| [0xE2, 2, 2, 8, id];
        let deals = [&[0xC2, 2, 6, 10, 2, b'A', b'l', 32, 9][..], &[0xC2, 2, 6, 10, 2, b'B', b'o', 24, 60]].concat();
        let sword = market(20, &[&deals[..], &page(7)].concat());
        let all = files(&[(7, "sword", &sword), (8, "wall", &page(8)), (9, "bright sword", &page(7))]);
        client.game = Game::new(Rc::new(all));
        Rc::make_mut(&mut client.stage.prices).files = client.game.appearances.clone();
        client.stage.change("cyclopedia-choice.tab", "items".into());
        client.stage.open_window(WINDOW);
        assert_eq!(client.step(), beasts([BeastRequest::Open]));
        client
    }

    fn names(&self) -> Vec<String> {
        let name = |place: usize| self.stage.text(&format!("cyclopedia.items.things.{place}.name"));
        (0..9).map(name).take_while(|name| !name.is_empty()).collect()
    }

    fn choose(&mut self, name: &str, value: impl Into<Value>) -> Vec<Order> {
        self.stage.change(&format!("cyclopedia-choice.items.{name}"), value.into());
        self.step()
    }

    fn worth(&self) -> [Option<f64>; 2] {
        ["worth", "grade"].map(|name| self.stage.number(&format!("cyclopedia.items.page.{name}")))
    }
}

fn told(id: u16) -> Message {
    let about = vec![("Attack".to_owned(), "14".to_owned()), ("Weight".to_owned(), "35.00 oz".to_owned())];
    let item = Item { id, ..Item::default() };
    Message::Closer {
        window: CloserWindow::Cyclopedia,
        things: vec![Seen { name: "sword".into(), item, about, ..Seen::default() }],
    }
}

#[test]
fn an_item_is_found_and_told() {
    let mut client = Client::with_items();
    assert!(client.names().is_empty());
    client.choose("kind", "unassigned");
    assert_eq!(client.names(), ["wall"]);
    client.choose("search", "sword");
    // The bright one only looks different.
    assert_eq!(client.names(), ["sword"]);
    let texts = |client: &Client| client.stage.interface.texts().collect::<Vec<_>>().join("\n");
    assert!(texts(&client).contains("Please select an item"));
    assert_eq!(client.choose("chosen", "7:0"), [Order::LookCloser(SWORD)]);
    assert!(texts(&client).contains("Loading, please wait..."));
    client.cyclopedia.hear(&told(WALL));
    client.step();
    assert!(texts(&client).contains("Loading, please wait..."));
    client.cyclopedia.hear(&told(SWORD));
    assert!(client.step().is_empty());
    let shown = texts(&client);
    for part in ["Attack: 14\nWeight: 35.00 oz", "9 gp, Al\n", "60 gp, Bo\n"] {
        assert!(shown.contains(part), "{part} in {shown}");
    }
}

#[test]
fn the_player_says_what_it_is_worth() {
    let mut client = Client::with_items();
    let price = MarketPrice { item: SWORD, tier: None, price: 20_000 };
    Rc::make_mut(&mut client.stage.prices).learn(&[price]);
    client.choose("chosen", "7:0");
    assert_eq!(client.worth(), [Some(9.0), Some(1.0)]);
    client.choose("source", "market");
    assert_eq!(client.worth(), [Some(20_000.0), Some(3.0)]);
    // Only with a premium account.
    client.choose("own", "5000");
    assert_eq!(client.worth(), [Some(20_000.0), Some(3.0)]);
    let standing = kinetix_protocol::Standing { has_premium: true, ..Default::default() };
    client.game.state.apply(&Message::Standing(standing), &|_| false).unwrap();
    client.choose("own", "5x000");
    assert_eq!(
        (client.worth(), client.stage.text("cyclopedia-choice.items.own")),
        ([Some(5_000.0), Some(2.0)], "5000".into())
    );
    client.choose("own", "");
    assert_eq!(client.worth(), [Some(20_000.0), Some(3.0)]);
    // Each thing has its own.
    client.choose("chosen", "8:0");
    assert_eq!(client.stage.text("cyclopedia-choice.items.source"), "npc");
    assert_eq!(client.worth(), [Some(0.0), Some(0.0)]);
}

#[test]
fn what_a_creature_leaves_opens_its_page_and_back() {
    let mut client = Client::with_items();
    client.stage.change("cyclopedia-choice.tab", "bestiary".into());
    client.step();
    client.stage.change("cyclopedia-choice.item", 9_u32.into());
    assert_eq!(client.step(), [Order::LookCloser(SWORD)]);
    let chosen = ["tab", "items.chosen", "items.kind"].map(|name| client.stage.text(&format!("{CHOICE}.{name}")));
    assert_eq!(chosen, ["items", "7:0", "swords"]);
    client.click("#back");
    assert_eq!(client.stage.text("cyclopedia-choice.tab"), "bestiary");
    client.step();
    assert!(!client.stage.is_true("cyclopedia.can-back"));
}

#[test]
fn the_page_changes_the_list_of_the_quick_loot() {
    let mut client = Client::with_items();
    let (mut loot, mut hands) = (Loot::default(), crate::hands::Hands::default());
    loot.open(&mut client.stage, &client.layouts);
    client.choose("chosen", "7:0");
    let mut follow = |client: &mut Client| {
        let (state, files) = (&client.game.state, &client.game.appearances);
        loot.update(state, files, &mut hands, &mut client.stage, &client.layouts).0
    };
    follow(&mut client);
    client.step();
    client.click(".item-skipped");
    assert_eq!(follow(&mut client), [Order::LootList { accepts: false, things: vec![SWORD] }]);
    // Another thing does not change what was chosen for this one.
    client.choose("chosen", "8:0");
    assert!(follow(&mut client).is_empty() && !client.stage.is_true("cyclopedia-choice.items.is-listed"));
    client.choose("chosen", "7:0");
    assert!(follow(&mut client).is_empty() && client.stage.is_true("cyclopedia-choice.items.is-listed"));
    client.step();
    client.click(".item-skipped");
    assert_eq!(follow(&mut client), [Order::LootList { accepts: false, things: vec![] }]);
}
