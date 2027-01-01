// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::{Item, Outfit, Worn, WornThing};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const WEAPON: u8 = 6;

fn thing(id: u16, name: &str) -> Seen {
    Seen {
        name: name.into(),
        item: Item { id, tier: 2, ..Item::default() },
        imbuements: vec![3, 79],
        about: vec![("Attack".into(), "53".into()), ("Weight".into(), "64.00 oz".into())],
    }
}

fn player() -> Message {
    let worn = Worn {
        name: "Ana".into(),
        outfit: Outfit { look: 131, colors: [1, 2, 3, 4], addons: 3, ..Outfit::default() },
        things: vec![WornThing { slot: WEAPON, thing: thing(9, "blade") }],
        about: vec![("Level".into(), "120".into())],
    };
    Message::CloserPlayer { player: 7, worn: Box::new(worn) }
}

struct Looking {
    stage: Stage,
    files: Appearances,
    inspections: Inspections,
}

impl Looking {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        Self { stage, files: Appearances::read(&[]).unwrap(), inspections: Inspections::default() }
    }

    fn step(&mut self) {
        self.stage.update();
        self.inspections.update(&self.files, Some(7), &mut self.stage);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
    }

    fn click(&mut self, selector: &str) {
        self.stage.click(selector).unwrap_or_else(|| panic!("{selector} is not there"));
        self.step();
    }

    fn text(&self, name: &str) -> String {
        self.stage.text(&format!("inspect.character.{name}"))
    }
}

#[test]
fn what_a_player_wears_is_chosen_in_the_window() {
    let mut bob = Looking::new();
    bob.inspections.hear(&player());
    bob.step();
    assert!(bob.stage.interface.is_open(PLAYER));
    assert_eq!((bob.text("name"), bob.text("text")), ("Ana".into(), "Level: 120".into()));

    bob.click("large-slot > .thing");
    assert_eq!((bob.text("name"), bob.text("chosen")), ("blade".into(), "left-hand".into()));
    assert_eq!(bob.text("text"), "Attack: 53\nWeight: 64.00 oz");
    assert_eq!(bob.inspections.person.as_ref().unwrap().text(), "blade\nAttack: 53\nWeight: 64.00 oz");
    // In the window, pressing it again changes nothing.
    bob.click("large-slot > .thing");
    assert_eq!(bob.text("chosen"), "left-hand");

    bob.click("inspect-turn > icon-button");
    assert!(bob.stage.is_true("inspect.character.shows-outfit"));
    assert_eq!((bob.text("name"), bob.text("chosen")), ("Ana".into(), String::new()));
    bob.click("inspect-turn > icon-button");
    assert!(!bob.stage.is_true("inspect.character.shows-outfit"));

    bob.click("#inspect-character #close");
    assert!(!bob.stage.interface.is_open(PLAYER));
}

#[test]
fn in_the_page_a_second_press_goes_back_to_the_player() {
    let mut bob = Looking::new();
    let Message::CloserPlayer { worn, .. } = player() else { panic!() };
    let mut person = Person::new(&worn);
    let mut press = |name: &str| {
        bob.stage.change("somewhere.slot", name.into());
        person.choose("somewhere", true, &mut bob.stage)
    };
    // There is nothing on the head.
    assert!(!press("head") && !press("nowhere"));
    assert!(press("left-hand") && press("left-hand"));
    assert_eq!(person.text(), "Ana\nLevel: 120");
}

#[test]
fn a_thing_has_its_own_window_but_not_for_the_cyclopedia() {
    let mut bob = Looking::new();
    bob.inspections.hear(&Message::Closer { window: CloserWindow::Cyclopedia, things: vec![thing(9, "blade")] });
    bob.inspections.hear(&Message::Closer { window: CloserWindow::Inspection, things: Vec::new() });
    bob.step();
    assert!(!bob.stage.interface.is_open(THING));
    bob.inspections
        .hear(&Message::Closer { window: CloserWindow::Inspection, things: vec![thing(9, "blade"), thing(8, "rope")] });
    bob.step();
    assert!(bob.stage.interface.is_open(THING));
    assert_eq!(bob.stage.text("inspect.things.1.name"), "rope");
    // The last pictures are in another image.
    let cell = |place: u8| bob.stage.value(&format!("inspect.things.0.imbuements.{place}"));
    assert_eq!((cell(0), cell(1)), (imbuement(3), imbuement(79)));
    assert_eq!(imbuement(79), Value::map([("sheet", "second".into()), ("cell", 15.into())]));
    bob.inspections.close(&mut bob.stage);
    assert!(!bob.stage.interface.is_open(THING) && bob.stage.value("inspect") == Value::Nil);
}

#[test]
fn a_weapon_leads_to_what_was_learned_with_it() {
    let mut bob = Looking::new();
    // The number of what is learned with the sword is in its flags.
    let sword = crate::wares::tests::market(20, &[0xEA, 3, 2, 8, 9]);
    bob.files = crate::wares::tests::files(&[(9, "blade", &sword)]);
    bob.inspections.hear(&Message::Closer { window: CloserWindow::Inspection, things: vec![thing(9, "blade")] });
    bob.inspections.hear(&player());
    bob.step();
    bob.click("#inspect-object .proficiency");
    assert_eq!(bob.stage.text("proficiency-choice.of"), "9");
    assert!(bob.stage.click("#inspect-character .proficiency").is_none());
    bob.click("large-slot > .thing");
    bob.click("#inspect-character .proficiency");
    // Another player has nothing to show here.
    bob.inspections.player = 8;
    bob.click("inspect-turn > icon-button");
    assert!(!bob.stage.is_true("inspect.character.is-own"));
}
