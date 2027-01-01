// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How hard a fight will be: who chooses it, and how the window closes.

use kinetix_protocol::{Difficulty, DifficultyNews, DifficultyQuestion};

use super::*;

const ASKED: &str = "boss-difficulty";
const LEVEL: &str = "boss-difficulty-choice.level";

fn chosen(level: u16) -> Difficulty {
    Difficulty { level, against: vec![format!("{level}0% more damage")], rewards: vec!["More loot".into()] }
}

fn question(leads: bool) -> DifficultyNews {
    let team = ["Ana", "Bob", "", "", ""].map(str::to_owned);
    DifficultyNews::Asked(Box::new(DifficultyQuestion {
        number: 70_000,
        leads,
        race: 2,
        least: 0,
        most: 9,
        own_most: 7,
        luck_bonus: 12_345,
        team,
        chosen: chosen(1),
    }))
}

impl Client {
    fn asked(leads: bool) -> Self {
        let mut client = Self::new();
        for path in [ASKED, "boss-difficulty-choice"] {
            client.stage.change(path, Value::Nil);
        }
        assert!(client.tell(question(leads)).is_empty() && client.sees());
        client
    }

    fn tell(&mut self, news: DifficultyNews) -> Vec<Order> {
        self.hear(BeastNews::Bosses(BossNews::Difficulty(news)))
    }

    fn sees(&self) -> bool {
        self.stage.interface.is_open(ASKED)
    }

    fn later(&mut self, milliseconds: u64) -> Vec<Order> {
        let now = Instant::now() + Duration::from_millis(milliseconds);
        self.cyclopedia.update(now, &self.game, &mut self.stage, &self.layouts)
    }
}

#[test]
fn who_leads_chooses_and_begins() {
    let mut client = Client::asked(true);
    let text = |client: &Client, name: &str| client.stage.text(&format!("{ASKED}.{name}"));
    assert_eq!([text(&client, "name"), text(&client, "luck")], ["Cave Rat", "12.35%"]);
    assert_eq!(client.texts("boss-difficulty.team", "name"), ["Ana", "Bob", "", "", ""]);

    // It is told only once, when the number rests.
    client.stage.change(LEVEL, 4_u32.into());
    assert!(client.step().is_empty());
    client.stage.change(LEVEL, 5_u32.into());
    assert!(client.step().is_empty());
    assert_eq!(client.later(400), beasts([BeastRequest::ChooseDifficulty { question: 70_000, level: 5 }]));
    assert!(client.later(900).is_empty());
    client.tell(DifficultyNews::Changed(chosen(5)));
    assert_eq!(client.stage.value("boss-difficulty.against"), Value::List(vec!["50% more damage".into()]));
    assert_eq!(client.stage.number(LEVEL), Some(5.0));

    // By the buttons, one after the other.
    for _ in 0..3 {
        assert!(client.click(".foe .more").is_empty());
    }
    assert_eq!(client.stage.number(LEVEL), Some(8.0));

    // Nothing above what the team can choose, and the change that waits goes with it.
    client.stage.change(LEVEL, 99_u32.into());
    assert_eq!(client.click(".fight"), beasts([BeastRequest::FightBoss { question: 70_000, level: 9 }]));
    assert!(client.sees() && client.later(900).is_empty());
    client.tell(DifficultyNews::Closed);
    assert!(!client.sees() && client.stage.value(ASKED) == Value::Nil && client.cyclopedia.wake_at().is_none());
}

#[test]
fn the_others_only_see_it_or_leave() {
    let mut client = Client::asked(false);
    client.stage.change(LEVEL, 4_u32.into());
    client.stage.change("boss-difficulty-choice.answer", "fight".into());
    assert!(client.step().is_empty() && client.later(900).is_empty());
    client.tell(DifficultyNews::Changed(chosen(6)));
    assert_eq!(client.stage.number("boss-difficulty.level"), Some(6.0));
    assert_eq!(client.click("#leave"), beasts([BeastRequest::LeaveBoss(70_000)]));
    assert!(!client.sees() && client.step().is_empty());
}

#[test]
fn closing_the_window_gives_up_and_a_late_change_opens_nothing() {
    let mut client = Client::asked(true);
    client.stage.close(ASKED);
    assert_eq!(client.step(), beasts([BeastRequest::LeaveBoss(70_000)]));
    assert!(client.tell(DifficultyNews::Changed(chosen(6))).is_empty() && !client.sees());
    client.tell(DifficultyNews::Closed);
    client.tell(question(false));
    assert!(client.sees());
}

#[test]
fn the_fire_and_the_dragon_move_while_it_is_open() {
    let mut client = Client::asked(false);
    let flame = |client: &Client| client.stage.number("boss-difficulty.flames.left").unwrap();
    let first = flame(&client);
    assert!(client.cyclopedia.wake_at().unwrap() <= Instant::now() + Duration::from_millis(100));
    client.later(250);
    // On a slow machine it may already be at the beginning again.
    assert_ne!(flame(&client), first);
    client.later(1500);
    assert_eq!(client.stage.number("boss-difficulty.dragon"), Some(6.0));
}
