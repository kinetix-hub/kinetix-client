// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Gem Atelier and the Fragment Workshop.

use kinetix_protocol::GemRequest;

use super::*;

/// Every slice full, with two gems in vessels and three pages of them.
fn full() -> Wheel {
    let mut wheel = wheel();
    wheel.slices = std::array::from_fn(|at| board::BOARD[at].most);
    wheel.level_points = 3000;
    wheel.vessels = [Some(3), None, Some(6), None, None, None, None, None];
    wheel.gems = vec![
        WheelGem { id: 3, is_locked: false, quality: 0, mods: [31, 0, 0] },
        WheelGem { id: 4, is_locked: true, quality: 0, mods: [22, 0, 0] },
        WheelGem { id: 5, is_locked: false, quality: 1, mods: [15, 34, 0] },
        WheelGem { id: 6, is_locked: false, quality: 2, mods: [9, 27, 44] },
        WheelGem { id: 7, is_locked: false, quality: 2, mods: [0, 37, 42] },
    ];
    wheel.gems.extend((10..40).map(|id| WheelGem { id, is_locked: false, quality: 0, mods: [5, 0, 0] }));
    wheel.basic_grades = vec![(31, 1), (15, 2), (9, 3), (34, 0)];
    wheel.supreme_grades = vec![(42, 2), (44, 1)];
    wheel
}

impl Client {
    fn rich(page: &str) -> Self {
        let mut client = Self::new();
        for kind in [0, LESSER, GREATER] {
            client.own(kind, 20_000_000);
        }
        client.own(UNREVEALED[2], 1);
        client.stage.open_window(WINDOW);
        client.step();
        client.tell(OWN, Some(full()));
        client.choose("page", page);
        client
    }

    fn own(&mut self, kind: u8, amount: u64) {
        self.game.state.apply(&Message::Resource { kind, amount }, &|_| false).unwrap();
    }

    fn hear(&mut self, news: WheelNews) -> Vec<Order> {
        self.destiny.hear(&Message::Wheel(Box::new(news)));
        self.step()
    }

    fn list(&self, path: &str) -> usize {
        match self.stage.value(&format!("{DATA}.{path}")) {
            Value::List(all) => all.len(),
            _ => 0,
        }
    }
}

fn asks(request: GemRequest) -> Vec<Order> {
    vec![Order::Wheel(Box::new(WheelRequest::Gem(request)))]
}

#[test]
fn gems_are_listed_by_what_is_sought() {
    let mut client = Client::rich("atelier");
    assert_eq!(client.list("atelier.gems"), 12);
    assert_eq!(client.text("atelier.page"), "Page 1 / 3 (35 Gems)");
    client.choose("gem-page", 2);
    assert_eq!(client.list("atelier.gems"), 11);
    client.choose("gem-sought", "mana DRAIN");
    assert_eq!(client.text("atelier.page"), "Page 1 / 1 (1 Gems)");
    client.choose("gem-sought", "gift");
    assert_eq!(client.text("atelier.page"), "Page 0 / 0 (0 Gems)");
    client.choose("gem-sought", "");
    client.choose("gem-locked", true);
    assert_eq!(client.list("atelier.gems"), 1);
}

#[test]
fn a_gem_goes_from_a_vessel_to_another() {
    let mut client = Client::rich("atelier");
    assert!(client.stage.is_true("wheel.atelier.place.off"));
    client.choose("vessel", 0);
    assert_eq!(
        (client.destiny.atelier.gem, client.stage.text("wheel-choice.gem-quality").as_str()),
        (Some(3), "lesser")
    );
    assert_eq!(client.text("atelier.place.text"), "Remove from Vessel");
    client.choose("gem", 4);
    assert_eq!(client.text("atelier.place.text"), "Replace Vessel");
    assert_eq!(client.choose("act", "place"), []);
    assert_eq!(client.destiny.view.as_ref().unwrap().plan.vessels[0], Some(4));
    assert!(client.stage.is_true("wheel.foot.is-dirty"));
    client.choose("act", "place");
    assert_eq!(client.destiny.view.as_ref().unwrap().plan.vessels[0], None);
    client.choose("gem", 3);
    assert_eq!(client.choose("act", "dismantle"), []);
    assert!(client.text("atelier.dismantle.why").starts_with("Apply the changes"), "the server still has it there");
    assert!(!client.has(dialogs::QUESTION));
}

#[test]
fn a_gem_is_dismantled_only_after_asking() {
    let mut client = Client::rich("atelier");
    client.choose("gem", 4);
    assert_eq!(client.choose("act", "dismantle"), [], "it is locked");
    assert_eq!(client.choose("lock", 4), asks(GemRequest::Lock(4)));
    client.choose("gem", 5);
    client.choose("act", "dismantle");
    assert!(client.has(dialogs::QUESTION));
    assert_eq!(client.choose("answer", "no"), []);
    client.choose("act", "dismantle");
    assert_eq!(client.choose("answer", "yes"), asks(GemRequest::Dismantle(5)));
}

#[test]
fn a_revealed_gem_is_found() {
    let mut client = Client::rich("atelier");
    assert_eq!(client.choose("act", "reveal-0"), [], "there is none of them");
    assert_eq!(client.choose("act", "reveal-2"), asks(GemRequest::Reveal(2)));
    client.choose("gem-sought", "nothing like this");
    client.hear(WheelNews::Revealed(99));
    let mut wheel = full();
    wheel.gems.push(WheelGem { id: 99, is_locked: false, quality: 2, mods: [1, 2, 3] });
    client.tell(OWN, Some(wheel));
    assert_eq!(client.destiny.atelier.gem, Some(99));
    assert_eq!(client.text("atelier.page"), "Page 3 / 3 (36 Gems)");
}

#[test]
fn the_player_chooses_between_two_mods() {
    let mut client = Client::rich("atelier");
    client.choose("gem", 6);
    assert_eq!(client.choose("act", "reshape-2"), asks(GemRequest::Reshape { gem: 6, place: 2 }));
    client.hear(WheelNews::Reshaped { quality: 2, mods: [9, 27, 0] });
    assert!(client.has(reshape::WINDOW));
    assert_eq!(client.stage.text("wheel-reshape.new.text"), "+0.28% Dodge");
    assert_eq!(client.choose("reshaped", "new"), asks(GemRequest::Accept { gem: 6, place: 2 }));
    assert!(!client.has(reshape::WINDOW));
    client.choose("act", "reshape-0");
    client.hear(WheelNews::Reshaped { quality: 2, mods: [1, 27, 0] });
    assert_eq!(client.choose("reshaped", "keep"), []);
    assert_eq!(client.hear(WheelNews::Reshaped { quality: 2, mods: [1, 27, 0] }), []);
    assert!(!client.has(reshape::WINDOW), "nothing was asked for");
}

#[test]
fn a_mod_is_found_and_improved() {
    let mut client = Client::rich("workshop");
    assert_eq!((client.list("workshop.mods"), client.text("workshop.page").as_str()), (30, "Page 1 / 3 (73 Mods)"));
    assert_eq!((client.text("workshop.points").as_str(), client.text("workshop.stats").as_str()), ("+1", "+45"));
    assert_eq!(client.choose("act", "improve"), asks(GemRequest::Improve { is_supreme: false, number: 0 }));
    client.choose("mod-kind", "in-vessel");
    assert_eq!(client.list("workshop.mods"), 4);
    client.choose("page", "atelier");
    client.choose("to-mod", 1042);
    client.step();
    assert_eq!(client.stage.text("wheel-choice.page"), "workshop");
    assert!(client.text("workshop.chosen.name").starts_with("Aug. "));
    assert_eq!(client.choose("act", "improve"), [], "75 million are needed");
    client.choose("mod-sought", "nothing like this");
    assert_eq!(client.text("workshop.chosen"), "");
}

#[test]
fn prices_get_shorter_when_there_is_no_room() {
    let client = Client::opened();
    let stage = &client.stage;
    let fits = |amount: u64, room: f64| prices::fitting(amount, room, &stage.interface);
    assert_eq!(fits(125_000, 52.0), "125,000");
    assert_eq!(fits(125_000, 51.0), "125 k");
    assert_eq!(fits(1_000_000, 51.0), "1,000 k");
    assert_eq!(fits(12_500_000, 49.0), "12 kk");
    assert_eq!(fits(3, 1.0), "3");
}
