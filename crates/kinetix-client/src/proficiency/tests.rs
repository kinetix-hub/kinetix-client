// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The weapons with the real files and without a window.

use kinetix_assets::Proficiencies;
use kinetix_protocol::{Seen, Standing};

use super::perks::option;
use super::*;
use crate::arguments::Arguments;
use crate::wares::tests::{files, market};

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const SWORD: u16 = 1;
const CROSSBOW: u16 = 2;
/// Three levels: attack or defence, critical hits or the chance of them, and a spell.
const TREES: &str = r#"[{"ProficiencyId": 9, "Levels": [
    {"Perks": [{"Type": 0, "Value": 2}, {"Type": 1, "Value": 3}]},
    {"Perks": [{"Type": 12, "Value": 0.125}, {"Type": 8, "Value": 0.01}]},
    {"Perks": [{"Type": 5, "AugmentType": 6, "SpellId": 80, "Value": -6}]}]}]"#;

struct Client {
    stage: Stage,
    game: Game,
    masteries: Masteries,
    now: Instant,
}

fn skill(experience: u32, picked: &[Place], shaped: &[ShapedPerk]) -> WeaponSkill {
    WeaponSkill { weapon: SWORD, experience, picked: picked.to_vec(), shaped: shaped.to_vec() }
}

fn asks(request: ProficiencyRequest) -> Order {
    Order::Proficiency(request)
}

fn picks(perks: &[Place]) -> Order {
    asks(ProficiencyRequest::Pick { weapon: SWORD, perks: perks.to_vec() })
}

fn works(work: PerkWork) -> Order {
    asks(ProficiencyRequest::Work { weapon: SWORD, perk: (0, 0), work })
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE, SHAPE, RESHAPE, OPTIONS, QUESTION] {
            stage.change(path, Value::Nil);
        }
        // Both learn by the same tree. The second one is a crossbow.
        let learns = [0xEA, 3, 2, 8, 9];
        let crossbow = [&learns[..], &[0x80, 4, 6]].concat();
        let all = files(&[
            (1, "Sword", &market(20, &learns)),
            (2, "Crossbow", &market(19, &crossbow)),
            (3, "Gem", &market(15, &[])),
        ]);
        let mut game = Game::new(Rc::new(all));
        game.proficiencies = Proficiencies::read(TREES.as_bytes()).unwrap();
        let standing = Standing { vocation: 1, ..Standing::default() };
        game.state.apply(&Message::Standing(standing), &|_| false).unwrap();
        let mut client = Self { stage, game, masteries: Masteries::default(), now: Instant::now() };
        client.stand(true, 5_000);
        client
    }

    /// With the sword in the hand.
    fn opened(skill: WeaponSkill) -> Self {
        let mut client = Self::new();
        client.hear(ProficiencyNews::Held { weapon: Some(SWORD), experience: skill.experience, may_pick: true });
        client.stage.open_window(WINDOW);
        let shows = [
            asks(ProficiencyRequest::ShowAll),
            Order::LookCloserAtWeapon(SWORD),
            asks(ProficiencyRequest::Show(SWORD)),
        ];
        assert_eq!(client.step(), shows);
        client.hear(ProficiencyNews::Weapon(skill));
        client
    }

    fn stand(&mut self, is_protected: bool, dust: u64) {
        let marks = if is_protected { 1 << 14 } else { 0 };
        for message in [Message::Conditions { marks, taint: 0 }, Message::Resource { kind: DUST, amount: dust }] {
            self.game.state.apply(&message, &|_| false).unwrap();
        }
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let orders = self.masteries.update(self.now, &self.game, &mut self.stage);
        self.stage.update();
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn hear(&mut self, news: ProficiencyNews) {
        self.masteries.hear(&Message::Proficiency(Box::new(news)));
        assert_eq!(self.step(), []);
    }

    fn choose(&mut self, name: &str, value: impl Into<Value>) -> Vec<Order> {
        self.stage.change(&choice(name), value.into());
        self.step()
    }

    fn pick(&mut self, at: Place) {
        assert_eq!(self.choose("perk", words::code(at)), []);
    }

    /// Asks for a work and says yes.
    fn work(&mut self, act: &str) -> Vec<Order> {
        assert_eq!(self.choose("act", act), []);
        assert!(self.has(QUESTION), "{act}");
        self.choose("answer", "yes")
    }

    fn text(&self, path: &str) -> String {
        self.stage.text(&format!("{DATA}.{path}"))
    }

    fn why(&self) -> String {
        self.text("work.why")
    }

    fn has(&self, window: &str) -> bool {
        self.stage.interface.is_open(window)
    }
}

#[test]
fn a_weapon_shows_how_far_the_character_is() {
    let mut client = Client::opened(skill(25_000, &[(0, 1)], &[]));
    assert_eq!(client.text("weapon.name"), "Sword");
    assert_eq!(client.text("weapon.text"), "25,000 / 100,000");
    assert_eq!(client.text("weapon.left"), "75,000 XP for next level");
    assert_eq!(client.text("weapon.level"), "2");
    assert_eq!(client.text("weapon.of-all"), "25,000 / 2,000,000");
    let stage = &client.stage;
    let level = |at: usize| match stage.value("proficiency.levels") {
        Value::List(all) => all[at].clone(),
        other => panic!("{other}"),
    };
    let of = |at: usize, name: &str| level(at).get(name).cloned().unwrap_or_default().to_string();
    assert_eq!([0, 1, 2].map(|at| of(at, "star")), ["silver", "silver", "dark"]);
    assert_eq!([0, 1, 2].map(|at| of(at, "share")), ["100", "100", "0"]);
    assert_eq!([0, 1].map(|at| of(at, "about")), ["+3 defence", ""]);
    let about = vec![("Attack".to_owned(), "50".to_owned())];
    let seen = Seen { name: "Sword".into(), item: Default::default(), imbuements: Vec::new(), about };
    client.masteries.hear(&Message::Closer { window: CloserWindow::Proficiency, things: vec![seen] });
    client.step();
    assert_eq!(client.text("weapon.about"), "Attack: 50");
    client.hear(ProficiencyNews::Weapon(skill(2_000_000, &[], &[])));
    assert_eq!(client.text("weapon.left"), "Mastery achieved");
    assert_eq!(client.text("weapon.shine"), "gold");
    assert!(client.choose("weapon", u32::from(CROSSBOW)).contains(&asks(ProficiencyRequest::Show(CROSSBOW))));
    assert_eq!(client.text("weapon.text"), "0 / 600");
}

#[test]
fn perks_are_picked_and_only_then_sent() {
    let mut client = Client::opened(skill(25_000, &[(0, 1)], &[]));
    client.pick((0, 0));
    client.pick((1, 1));
    // This level was not reached, and there is no such perk.
    client.pick((2, 0));
    client.pick((1, 7));
    assert!(client.stage.is_true("proficiency.foot.is-dirty"));
    assert_eq!(client.choose("act", "apply"), [picks(&[(0, 0), (1, 1)])]);
    client.hear(ProficiencyNews::Weapon(skill(25_000, &[(0, 0), (1, 1)], &[])));
    assert!(!client.stage.is_true("proficiency.foot.is-dirty"));
    client.stand(false, 0);
    // Out of the protection zone only what has none yet may be picked.
    client.pick((0, 1));
    assert!(!client.stage.is_true("proficiency.foot.is-dirty"));
    client.choose("act", "reset");
    assert_eq!(client.choose("act", "apply"), []);
    client.stand(true, 0);
    client.choose("act", "reset");
    assert_eq!(client.choose("act", "ok"), [picks(&[])]);
    assert!(!client.has(WINDOW));
}

#[test]
fn changes_are_asked_about_before_they_are_lost() {
    let mut client = Client::opened(skill(25_000, &[], &[]));
    client.pick((0, 0));
    assert_eq!(client.choose("weapon", u32::from(CROSSBOW)), []);
    assert!(client.has(QUESTION));
    let orders = client.choose("answer", "yes");
    assert_eq!(orders.first(), Some(&picks(&[(0, 0)])));
    assert!(orders.contains(&asks(ProficiencyRequest::Show(CROSSBOW))));
    client.hear(ProficiencyNews::Weapon(skill(25_000, &[(0, 0)], &[])));
    client.choose("weapon", u32::from(SWORD));
    client.pick((1, 0));
    client.choose("act", "close");
    assert!(client.has(WINDOW) && client.has(QUESTION));
    assert_eq!(client.choose("answer", "no"), []);
    assert!(!client.has(WINDOW));
}

#[test]
fn a_perk_is_only_modified_when_nothing_is_missing() {
    let mut client = Client::opened(skill(25_000, &[(0, 0)], &[]));
    assert_eq!(client.why(), "Action not possible:\n• You need to select a perk.");
    client.pick((0, 0));
    assert_eq!(client.why(), "Action not possible:\n• Level 3 has not been unlocked yet.");
    assert_eq!(client.choose("act", "modify"), []);
    assert!(!client.has(QUESTION));
    client.hear(ProficiencyNews::Weapon(skill(100_000, &[(0, 0)], &[])));
    client.stand(false, 249);
    client.step();
    assert!(client.why().contains("protection zone") && client.why().contains("Not enough dust"));
    client.stand(true, 250);
    client.step();
    assert_eq!(client.why(), "");
    assert_eq!(client.work("modify"), [works(PerkWork::Shape)]);
    // The second one needs the mastery.
    let one = ShapedPerk { at: (0, 0), option: 282, rank: 0 };
    client.hear(ProficiencyNews::Weapon(skill(100_000, &[(0, 0), (1, 0)], &[one])));
    client.pick((1, 0));
    assert!(client.why().contains("Mastery has not been achieved."));
}

#[test]
fn a_shaped_perk_gets_better_and_changes_again() {
    let one = |option: u16, rank: u8| ShapedPerk { at: (0, 0), option, rank };
    let mut client = Client::opened(skill(100_000, &[(0, 0)], &[one(282, 1)]));
    client.pick((0, 0));
    client.choose("act", "modify");
    assert!(client.has(SHAPE));
    assert_eq!(client.stage.text("perk-shape.perk.about"), "+0.7% critical hit chance for auto-attacks");
    assert_eq!(client.stage.text("perk-shape.refine.price.text"), "200");
    assert!(client.stage.text("perk-shape.maximise.why").contains("Lunar Ascension Orbs"));
    assert_eq!(client.work("refine"), [works(PerkWork::Refine)]);
    // Not twice in the same second.
    client.choose("act", "refine");
    assert!(!client.has(QUESTION));
    client.now += PAUSE;
    client.step();
    assert_eq!(client.work("reshape"), [works(PerkWork::Reshape)]);
    client.hear(ProficiencyNews::Offers { weapon: SWORD, offers: vec![one(1, 2), one(285, 2)] });
    assert!(client.has(RESHAPE));
    client.choose("take", 7_u32);
    assert!(!client.has(QUESTION));
    client.choose("take", 1_u32);
    assert_eq!(client.choose("answer", "yes"), [works(PerkWork::Take(1))]);
    assert!(!client.has(RESHAPE));
    client.hear(ProficiencyNews::Weapon(skill(100_000, &[(0, 0)], &[])));
    assert!(!client.has(SHAPE), "it is what it was again");
}

#[test]
fn the_list_has_only_weapons() {
    let mut client = Client::opened(skill(25_000, &[], &[]));
    let names = |client: &Client| match client.stage.value("proficiency.things") {
        Value::List(all) => all.iter().map(|one| one.get("name").cloned().unwrap().to_string()).collect::<Vec<_>>(),
        other => panic!("{other}"),
    };
    assert_eq!(names(&client), ["Crossbow", "Sword"]);
    client.choose("kind", "swords");
    assert_eq!(names(&client), ["Sword"]);
    client.choose("kind", "weapons");
    client.choose("search", "CROSS");
    assert_eq!(names(&client), ["Crossbow"]);
}

#[test]
fn every_option_is_told_in_full() {
    let mut client = Client::new();
    let spells = client.masteries.spells(&client.stage);
    let words = Words { interface: &client.stage.interface, spells: &spells };
    let all: Vec<_> = perks::options().collect();
    assert_eq!(all.len(), 5 * 5 * 6 + 21 + 13);
    for number in all {
        for rank in [0, perks::MOST_RANK] {
            let perk = option(number, rank).unwrap();
            let (name, about) = (words.name(&perk), words.about(&perk));
            assert!(!name.is_empty() && !about.contains('{') && about.contains('+'), "{number}: {name}, {about}");
            assert!(!name.contains("proficiency.") && !about.contains("proficiency."), "{number}: {name}, {about}");
        }
    }
    assert!(option(7, 0).is_none() && option(0, 0).is_none() && option(u16::MAX, 0).is_none());
    assert_eq!(words.about(&option(289, 10).unwrap_or(UNKNOWN)), "");
    let flurry = Perk { kind: 5, value: -3600.0, of: 80, augment: 6, chance: 0.0 };
    assert!(words.about(&flurry).starts_with("-3,600s cooldown for "));
}

#[test]
fn a_press_picks_a_perk_and_modifies_it() {
    let mut client = Client::opened(skill(100_000, &[], &[]));
    client.stage.click("#proficiency .touched").unwrap();
    client.step();
    assert!(client.stage.is_true("proficiency.foot.is-dirty"));
    client.hear(ProficiencyNews::Weapon(skill(100_000, &[(0, 0)], &[])));
    client.stage.click("#proficiency .proficiency-full").unwrap();
    client.step();
    assert!(client.has(QUESTION));
}
