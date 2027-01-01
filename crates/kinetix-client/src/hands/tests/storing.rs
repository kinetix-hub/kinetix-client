// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Things that go to the stash, and the ones that the search in the locker found.

use kinetix_protocol::{Found as Search, OfferPage, Stow};
use kinetix_ui::Value;

use super::*;

fn kept(slot: u8, id: u16) -> Target {
    Target { spot: Spot::Inside { container: 0, slot }, id }
}

fn storing() -> Player {
    let mut player = Player::new("smart", vec![vec![thing(COINS, 9)]]);
    player.fill(
        0,
        true,
        vec![item(SWORD, 0), item(COINS, 50), item(BAG, 0), Item { left: Some((9, false)), ..item(SWORD, 0) }],
    );
    player
}

#[test]
fn the_menu_has_the_order_of_the_official_client() {
    let mut player = storing();
    let [sword, coins, bag, used] = [0, 1, 2, 3].map(|slot| player.inside(0, slot));
    let plain = ["Look", "Inspect", "Use", "-", "Move up", "Trade with ...", "-", "Add to Loot List"];
    assert_eq!(player.menu(sword), plain);
    player.stage.close("context-menu");
    player.hear(Message::AtHand { stash: true, market: false });
    let stows = [&plain[..], &["-", "Stow", "Stow all items of this type"]].concat();
    for at in [sword, coins] {
        assert_eq!(player.menu(at), stows);
        player.stage.close("context-menu");
    }
    assert_eq!(player.menu(used), plain, "the market does not want what was used");
    player.stage.close("context-menu");
    let whole = [
        "Look",
        "Inspect",
        "Open",
        "Open in new window",
        "-",
        "Move up",
        "Trade with ...",
        "-",
        "Manage Containers",
        "Add to Loot List",
        "-",
        "Stow container's content",
    ];
    assert_eq!(player.menu(bag), whole);
    player.stage.close("context-menu");
    let floor = player.tile(1);
    assert_eq!(player.menu(floor), ["Look", "Inspect", "Use", "-", "Trade with ...", "-", "Add to Loot List"]);
}

#[test]
fn the_offers_of_a_thing_are_seen_from_its_menu() {
    let mut player = storing();
    let sword = player.inside(0, 0);
    player.hear(Message::AtHand { stash: false, market: true });
    let order = Order::SeeOffers(OfferPage::Of { id: SWORD, tier: 0 }, false);
    assert_eq!(player.choose(sword, "Show in Market"), [order]);
}

#[test]
fn piles_ask_how_many_and_a_container_asks_first() {
    let mut player = storing();
    let [sword, coins, bag] = [0, 1, 2].map(|slot| player.inside(0, slot));
    player.hear(Message::AtHand { stash: true, market: false });
    let stow = |what, how| [Order::Stow { what, how }];
    assert_eq!(player.choose(sword, "Stow"), stow(kept(0, SWORD), Stow::Amount(1)));
    assert_eq!(player.choose(coins, "Stow all items of this type"), stow(kept(1, COINS), Stow::Alike));

    assert_eq!(player.choose(coins, "Stow"), []);
    assert_eq!(player.stage.text("move-amount.purpose"), "stow");
    player.hands.key(KeyCode::Digit7, &mut player.stage);
    player.hands.key(KeyCode::Enter, &mut player.stage);
    assert_eq!(player.step(), stow(kept(1, COINS), Stow::Amount(7)));

    assert_eq!(player.choose(bag, "Stow container's content"), []);
    assert!(player.stage.interface.is_open("container-question"));
    player.hands.answer_stow(false);
    assert_eq!(player.step(), []);
    player.stage.close("container-question");
    player.choose(bag, "Stow container's content");
    player.hands.answer_stow(true);
    player.hands.answer_stow(true);
    assert_eq!(player.step(), stow(kept(2, BAG), Stow::Contents), "only once");
    player.stage.close("container-question");
    player.stage.change("layout.containers.stow-silent", true.into());
    assert_eq!(player.choose(bag, "Stow container's content"), stow(kept(2, BAG), Stow::Contents));
}

#[test]
fn what_is_taken_out_has_a_limit() {
    let mut player = storing();
    let mut take = |id, kept, asks| {
        player.with(|hands, reach, stage| hands.take_out(id, kept, asks, reach, stage));
        let orders = player.step();
        player.hands.choose_amount(true, &mut player.stage);
        [orders, player.step()].concat()
    };
    let out = |id, amount| [Order::TakeFromStash { id, amount }];
    assert_eq!(take(COINS, 70_000, false), out(COINS, 10_000));
    assert_eq!(take(SWORD, 300, true), out(SWORD, 100));
    assert_eq!(take(SWORD, 1, true), out(SWORD, 1));
    assert_eq!(take(SWORD, 0, true), []);
    player.hands.held.ctrl = true;
    player.with(|hands, reach, stage| hands.take_out(COINS, 30, false, reach, stage));
    assert_eq!(player.step(), out(COINS, 30), "without a question");
}

#[test]
fn what_was_found_is_looked_at_opened_and_carried() {
    let mut player = storing();
    let found = Search { id: SWORD, depot: (1, vec![item(SWORD, 0)]), ..Search::default() };
    player.hear(Message::Found(Box::new(found)));
    let shown = Value::map([("id", u32::from(SWORD).into())]);
    player.stage.change("locker.items", Value::List(vec![shown]));
    player.stage.change("locker.found", Value::map([("name", "sword".into())]));
    player.stage.change("locker-choice.place", "depot".into());
    player.stage.open_window("depot-search");
    player.step();
    player.step();
    let at = player.middle("#depot-search .slots > item-slot");
    let target = Target { spot: Spot::Found { in_inbox: false, place: 0 }, id: SWORD };
    assert_eq!(player.click(Button::Left, at), [Order::Look(target)]);
    assert_eq!(player.choose(at, "Open item's container"), [Order::OpenFound { in_inbox: false, place: 0 }]);
    let floor = player.tile(1);
    let to = Spot::Tile { at: HOME.moved(1, 0, 0).unwrap(), index: 0 };
    assert_eq!(player.drag(at, floor), [Order::Move { what: target, to, amount: 1 }]);
    assert_eq!(player.drag(floor, at), [], "nothing is left there");
    // Another search took it away.
    player.hear(Message::Stored(vec![]));
    assert_eq!(player.click(Button::Left, at), []);
}
