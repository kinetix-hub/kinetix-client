// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::{Direction, Way};
use kinetix_protocol::{Creature, Kind, Outfit, Thing, Tile};

use super::*;

const ICE_STRIKE: u16 = 112;
const ICE_WAVE: u16 = 121;
const AVALANCHE: u16 = 115;
const RAT: u32 = 2;
const WOLF: u32 = 3;

pub fn someone(id: u32, name: &str, kind: Kind) -> Thing {
    Thing::Creature(Box::new(Creature {
        id,
        new: Some((name.into(), 0, 0)),
        kind,
        health: 100,
        direction: Direction::North,
        outfit: Outfit { look: 21, ..Outfit::default() },
        light: (0, 0),
        speed: 200,
        icons: Vec::new(),
        echo: None,
        skull: 0,
        shield: 0,
        bubble: 0,
        frame: 0xFF,
        closeness: kinetix_protocol::Closeness::default(),
        blocks: true,
    }))
}

impl Playing {
    /// With a rat two squares to the north and a wolf at the end of the screen.
    fn hunting(language: &str) -> Self {
        let mut new = Self::new(None, language);
        new.hear(Message::Spells(vec![ICE_STRIKE, ICE_WAVE]));
        let tile = |x, y, who| Tile { at: Position { x, y, z: 7 }, things: vec![who] };
        new.hear(Message::Map {
            center: Position { x: 100, y: 100, z: 7 },
            tiles: vec![
                tile(100, 100, someone(OWN, "Ana", Kind::Player(14))),
                tile(100, 98, someone(RAT, "Rat", Kind::Monster)),
                tile(107, 104, someone(WOLF, "Wolf", Kind::Monster)),
            ],
        });
        new.agree();
        new
    }

    fn change(&mut self, name: &str, value: impl Into<Value>) {
        self.stage.change(&format!("{PLACES}.{name}"), value.into());
    }

    fn choose(&mut self, row: &str, spell: u16) {
        self.change(&format!("{row}.choice"), u32::from(spell));
        self.change(&format!("{row}.on"), true);
    }

    /// What it asks for, with what is attacked followed as the game does.
    fn play(&mut self) -> Vec<Order> {
        let orders = self.step();
        orders.iter().for_each(|order| self.fight.asked(order));
        orders
    }
}

#[test]
fn it_chooses_a_monster_and_attacks_it() {
    let mut playing = Playing::hunting("en");
    assert_eq!(playing.play(), []);
    playing.change("combat.targets", true);
    playing.choose("attack-1", ICE_WAVE);
    playing.choose("attack-2", ICE_STRIKE);
    playing.change("attack-1.monsters", 2.0);
    let orders = playing.play();
    assert_eq!(orders, [Order::Attack { creature: RAT, count: 0 }]);
    assert_eq!(playing.play(), [cast("exori frigo")]);
    playing.step();
    assert!(playing.texts().contains("Attacking: Rat") && playing.texts().contains("Last: exori frigo"));
    // One is enough for the wave, that turns to who is attacked.
    playing.change("attack-1.monsters", 1.0);
    playing.now += Duration::from_secs(2);
    assert_eq!(playing.play(), [Order::Cast { words: "exevo frigo hur".into(), aim: Aim::Target }]);
    // The server gives the target back, so the other one is attacked.
    playing.now += Duration::from_secs(2);
    playing.fight.hear(&Message::TargetLost, 0);
    playing.change("attack-1.on", false);
    playing.change("attack-2.on", false);
    assert_eq!(playing.play(), [Order::Attack { creature: RAT, count: 0 }]);
    playing.fight.hear(&Message::TargetLost, 0);
    playing.now += Duration::from_millis(100);
    assert_eq!(playing.play(), [Order::Attack { creature: WOLF, count: 0 }]);
}

#[test]
fn what_the_player_does_goes_first() {
    let mut playing = Playing::hunting("en");
    playing.fight.asked(&Order::Attack { creature: RAT, count: 0 });
    playing.choose("attack-1", ICE_STRIKE);
    playing.by_hand = vec![cast("exevo frigo hur")];
    assert_eq!(playing.play(), []);
    assert!(playing.runner.wake_at().is_some_and(|at| at == playing.now + Duration::from_secs(3)));
    playing.now += Duration::from_secs(3);
    // A healing by hand does not hold the attacks.
    playing.by_hand = vec![cast("exura")];
    assert_eq!(playing.play(), [cast("exori frigo")]);
    // On the way to somewhere, nobody is attacked when the character would go after it.
    playing.change("attack-1.on", false);
    playing.change("combat.targets", true);
    playing.fight.hear(&Message::TargetLost, 0);
    playing.fight.asked(&Order::Tactics(kinetix_protocol::Tactics { chases: true, is_secure: true, pvp: 0 }));
    playing.by_hand = vec![Order::Path(vec![Way::North])];
    assert_eq!(playing.play(), []);
    playing.now += Duration::from_secs(1);
    assert_eq!(playing.play(), [Order::Attack { creature: RAT, count: 0 }]);
}

#[test]
fn a_rune_is_used_on_who_is_attacked() {
    let mut playing = Playing::hunting("en");
    playing.hear(Message::Belongings(vec![Carried { id: 3161, tier: 0, amount: 3 }]));
    let mut skills = playing.state.skills().clone();
    skills.magic.level = 4;
    playing.hear(Message::Skills(Box::new(skills)));
    playing.fight.asked(&Order::Attack { creature: RAT, count: 0 });
    playing.choose("attack-1", AVALANCHE);
    let what = Target { spot: ANYWHERE, id: 3161 };
    assert_eq!(playing.play(), [Order::UseOn { what, creature: RAT }]);
}

#[test]
fn the_page_lists_the_attacks_and_changes_their_order() {
    for language in ["en", "pt"] {
        let mut playing = Playing::hunting(language);
        playing.stage.open_window(WINDOW);
        playing.step();
        playing.click("#bot tabs .tab", 1);
        assert_eq!(playing.stage.text(PAGE), "combat");
        assert_eq!(playing.stage.interface.areas("attack-row", 100).len(), 6);
        playing.click("attack-row .slot", 1);
        playing.step();
        let texts = playing.texts();
        assert!(texts.contains("exori frigo") && !texts.contains("exura") && !texts.contains("exori gran ico"));
        playing.stage.change("bot-choice.picked", u32::from(ICE_WAVE).into());
        playing.step();
        assert!(!playing.is_open(chooser::WINDOW));
        // The one that hits many has a number of monsters too.
        playing.step();
        assert_eq!(playing.stage.interface.areas("attack-row stepper", 100).len(), 7);
        // The first one cannot go up.
        playing.click("attack-row > icon-button", 0);
        assert_eq!(playing.runner.choices.combat.rows[1].spell, Some(ICE_WAVE));
        playing.click("attack-row > icon-button", 1);
        playing.step();
        let rows = &playing.runner.choices.combat.rows;
        assert_eq!((rows[0].spell, rows[1].spell), (Some(ICE_WAVE), None));
        assert!(!playing.is_open(chooser::WINDOW));
    }
}
