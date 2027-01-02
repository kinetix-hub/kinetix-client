// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;

use kinetix_assets::{Spell, Spells, Vocation};
use kinetix_core::{Direction, Position};

use super::*;

mod combat;
mod hunt;
mod routine;
mod town;

const SPELLS: &str = include_str!("../../../tests/samples/spells.json");
const LIFE_POTION: u16 = 266;
const MANA_POTION: u16 = 268;

struct Fake {
    spells: Spells,
    unknown: Vec<&'static str>,
    waiting: Vec<u16>,
    kept: Vec<u16>,
    is_drinking: bool,
    things: BTreeMap<u16, u32>,
}

impl Fake {
    fn new() -> Self {
        let things = [(LIFE_POTION, 3), (MANA_POTION, 3)].into();
        let spells = Spells::read(SPELLS).unwrap();
        Self { spells, unknown: Vec::new(), waiting: Vec::new(), kept: Vec::new(), is_drinking: false, things }
    }

    fn id(&self, words: &str) -> u16 {
        self.spell_of(words).unwrap().id
    }

    fn row(&self, words: &str, below: u8) -> SpellRow {
        SpellRow { limit: Limit { is_on: true, below }, spell: Some(self.id(words)) }
    }
}

impl Game for Fake {
    fn spell(&self, id: u16) -> Option<&Spell> {
        self.spells.get(id)
    }

    fn spell_of(&self, words: &str) -> Option<&Spell> {
        self.spells.iter().find(|spell| spell.words == words)
    }

    fn knows(&self, spell: &Spell) -> bool {
        !self.unknown.contains(&spell.words.as_str())
    }

    fn mana_of(&self, spell: &Spell) -> i64 {
        spell.mana.into()
    }

    fn is_ready(&self, spell: &Spell) -> bool {
        !self.waiting.contains(&spell.id)
    }

    fn is_rune_ready(&self, spell: &Spell) -> bool {
        !self.waiting.contains(&spell.id) && self.can_use()
    }

    fn is_kept(&self, spell: &Spell) -> bool {
        self.kept.contains(&spell.id)
    }

    fn can_use(&self) -> bool {
        !self.is_drinking
    }

    fn amount(&self, thing: u16) -> u32 {
        self.things.get(&thing).copied().unwrap_or_default()
    }
}

const OFF: Limit = Limit { is_on: false, below: 50 };

fn nothing() -> Healing {
    let row = SpellRow { limit: OFF, spell: None };
    Healing {
        spells: Vec::new(),
        potions: Vec::new(),
        friends: Friends { row, names: None },
        shield: OFF,
        support: Support { row, when: When::LifeBelow },
        haste: (false, false),
    }
}

fn view<'a>(game: &'a Fake, life: u32, friends: &'a [Friend]) -> View<'a> {
    View {
        life: (life, 1000),
        mana: (900, 1000),
        shield: (0, 0),
        level: 100,
        magic: 50,
        vocation: Some(Vocation::Druid),
        has_premium: true,
        is_safe: false,
        is_hasted: false,
        is_strengthened: false,
        is_training: false,
        field: None,
        friends,
        game,
    }
}

fn drink(potion: u16, watches: Watched, below: u8) -> PotionRow {
    PotionRow { limit: Limit { is_on: true, below }, potion: Some(potion), watches }
}

fn words(doing: &[Doing]) -> Vec<String> {
    let of = |doing: &Doing| match doing {
        Doing::Cast { words, .. } => words.clone(),
        Doing::Drink { potion } => potion.to_string(),
        Doing::Throw { rune, creature, .. } => format!("{rune} on {creature}"),
        Doing::Attack { creature } => format!("attack {creature}"),
        Doing::Act(act) => format!("{act:?}"),
        Doing::Chore(chore) => format!("{chore:?}"),
    };
    doing.iter().map(of).collect()
}

fn decide(healing: &Healing, view: &View<'_>) -> Vec<String> {
    words(&Bot::default().decide(healing, &combat::nothing(), view, 0))
}

#[test]
fn the_lowest_limit_that_was_reached_is_the_most_urgent() {
    let mut game = Fake::new();
    let rows = vec![game.row("exura", 80), game.row("exura vita", 40), game.row("exura gran", 60)];
    let healing = Healing { spells: rows, ..nothing() };
    assert!(decide(&healing, &view(&game, 800, &[])).is_empty());
    assert_eq!(decide(&healing, &view(&game, 799, &[])), ["exura"]);
    assert_eq!(decide(&healing, &view(&game, 599, &[])), ["exura gran"]);
    assert_eq!(decide(&healing, &view(&game, 100, &[])), ["exura vita"]);
    // One that waits, or that there is no mana for, gives its turn.
    game.waiting.push(game.id("exura vita"));
    assert_eq!(decide(&healing, &view(&game, 100, &[])), ["exura gran"]);
    let poor = View { mana: (30, 1000), ..view(&game, 100, &[]) };
    assert_eq!(decide(&healing, &poor), ["exura"]);
    let obstacle = |row: usize| healing.spells[row].obstacle(Use::Own, &poor);
    assert_eq!([obstacle(0), obstacle(1)], [None, Some(Obstacle::NoMana)]);
    // Nobody heals who died, or whose life is not known yet.
    assert!(decide(&healing, &view(&game, 0, &[])).is_empty());
    assert!(decide(&healing, &View { life: (0, 0), ..view(&game, 1, &[]) }).is_empty());
}

#[test]
fn a_potion_for_life_comes_before_one_for_mana_and_together_with_a_spell() {
    let mut game = Fake::new();
    let potions = vec![drink(MANA_POTION, Watched::Mana, 95), drink(LIFE_POTION, Watched::Life, 50)];
    let healing = Healing { spells: vec![game.row("exura", 50)], potions, ..nothing() };
    assert_eq!(decide(&healing, &view(&game, 900, &[])), ["268"]);
    assert_eq!(decide(&healing, &view(&game, 400, &[])), ["exura", "266"]);
    game.things.remove(&LIFE_POTION);
    assert_eq!(decide(&healing, &view(&game, 400, &[])), ["exura", "268"]);
    assert_eq!(healing.potions[1].obstacle(&view(&game, 400, &[])), Some(Obstacle::NoneLeft));
    game.is_drinking = true;
    assert_eq!(decide(&healing, &view(&game, 400, &[])), ["exura"]);
}

#[test]
fn it_waits_for_the_answer_of_the_server() {
    let mut game = Fake::new();
    let spells = vec![game.row("exura", 90)];
    let healing = Healing { spells, potions: vec![drink(LIFE_POTION, Watched::Life, 90)], ..nothing() };
    let mut bot = Bot::default();
    let asked = bot.decide(&healing, &combat::nothing(), &view(&game, 100, &[]), 0);
    // What did not leave is wanted again.
    assert_eq!(bot.decide(&healing, &combat::nothing(), &view(&game, 100, &[]), 10), asked);
    asked.iter().for_each(|doing| bot.did(doing, 10));
    assert!(bot.decide(&healing, &combat::nothing(), &view(&game, 100, &[]), 20).is_empty());
    assert_eq!(bot.wake_at(10), Some(1_010));
    // The spell was cast and can be cast again; nothing was said of the potion.
    game.waiting.push(game.id("exura"));
    assert!(bot.decide(&healing, &combat::nothing(), &view(&game, 100, &[]), 100).is_empty());
    game.waiting.clear();
    assert_eq!(words(&bot.decide(&healing, &combat::nothing(), &view(&game, 100, &[]), 900)), ["exura"]);
    assert_eq!(words(&bot.decide(&healing, &combat::nothing(), &view(&game, 100, &[]), 1_010)), ["exura", "266"]);
}

#[test]
fn the_weakest_friend_is_healed() {
    let game = Fake::new();
    let friend = |name: &str, life, is_in_party| Friend { name: name.into(), life, is_in_party };
    let friends = [friend("Ana", 40, true), friend("Bo\"b", 30, true), friend("Eva", 10, false), friend("Zé", 0, true)];
    let mut healing = nothing();
    healing.friends.row = game.row("exura sio", 60);
    assert_eq!(decide(&healing, &view(&game, 1000, &friends)), ["exura sio \"Bob\""]);
    healing.friends.names = Some(vec!["eva".into(), "ana".into()]);
    assert_eq!(decide(&healing, &view(&game, 1000, &friends)), ["exura sio \"Eva\""]);
    healing.friends.names = Some(Vec::new());
    assert!(decide(&healing, &view(&game, 1000, &friends)).is_empty());
    assert_eq!(healing.friends_obstacle(&view(&game, 1000, &friends)), Some(Obstacle::NoNames));
}

#[test]
fn the_shield_the_haste_and_the_support_are_cast_when_they_are_missing() {
    let game = Fake::new();
    let full = view(&game, 1000, &[]);
    let shield = Healing { shield: Limit { is_on: true, below: 30 }, ..nothing() };
    assert_eq!(decide(&shield, &full), ["utamo vita"]);
    assert!(decide(&shield, &View { shield: (300, 1000), ..view(&game, 1000, &[]) }).is_empty());
    assert_eq!(decide(&shield, &View { shield: (299, 1000), ..view(&game, 1000, &[]) }), ["utamo vita"]);
    let safe = View { is_safe: true, ..view(&game, 1000, &[]) };
    assert!(decide(&shield, &safe).is_empty());
    assert_eq!(shield.shield_obstacle(&safe), Some(Obstacle::InProtection));

    let haste = |also_safe| Healing { haste: (true, also_safe), ..nothing() };
    assert_eq!(decide(&haste(false), &full), ["utani gran hur"]);
    let young = View { level: 14, ..view(&game, 1000, &[]) };
    assert_eq!((decide(&haste(false), &young), haste(false).haste_obstacle(&young)), (vec!["utani hur".into()], None));
    let child = View { level: 1, ..view(&game, 1000, &[]) };
    assert_eq!(haste(false).haste_obstacle(&child), Some(Obstacle::LowLevel));
    assert!(decide(&haste(false), &View { is_hasted: true, ..view(&game, 1000, &[]) }).is_empty());
    assert!(decide(&haste(false), &safe).is_empty());
    assert_eq!(decide(&haste(true), &safe), ["utani gran hur"]);

    let support = Support { row: game.row("utura mas sio", 50), when: When::Monsters(2) };
    let support = Healing { support, ..nothing() };
    let near = [combat::monster(1, 3, 0), combat::monster(2, 0, -3), combat::monster(3, 4, 0)];
    let field = |monsters| Some(combat::field(monsters, None));
    assert!(decide(&support, &View { field: field(&near[1..]), ..view(&game, 100, &[]) }).is_empty());
    let hunting = View { field: field(&near), ..view(&game, 1000, &[]) };
    assert_eq!(decide(&support, &hunting), ["utura mas sio"]);
    assert!(decide(&support, &View { is_strengthened: true, ..hunting }).is_empty());
}

#[test]
fn only_what_does_what_is_asked_can_be_chosen() {
    let mut game = Fake::new();
    let of = |wanted| game.spells.iter().filter(move |spell| fits(spell, wanted)).map(|spell| spell.words.as_str());
    let (own, friend, support): (Vec<_>, Vec<_>, Vec<_>) =
        (of(Use::Own).collect(), of(Use::Friend).collect(), of(Use::Support).collect());
    assert!(own.contains(&"exura gran mas res") && !own.iter().any(|words| words.starts_with("exana")));
    assert_eq!(friend, ["exura sio"]);
    for words in ["utura", "utani hur", "exeta res", "utamo tempo san"] {
        assert!(support.contains(&words), "{words}");
    }
    // Casting one of these again turns it off, or it is not for a fight.
    for words in ["utito tempo", "exori kor tempo", "utamo vita", "utevo lux", "exani tera", "utevo gran res dru"] {
        assert!(!support.contains(&words), "{words}");
    }
    let mut row = game.row("exura ico", 50);
    let obstacle = |row: &SpellRow, game: &Fake| row.obstacle(Use::Own, &view(game, 100, &[]));
    assert_eq!(obstacle(&row, &game), Some(Obstacle::OtherVocation));
    row.spell = Some(game.id("utani hur"));
    assert_eq!(obstacle(&row, &game), Some(Obstacle::WrongKind));
    row.spell = Some(u16::MAX);
    assert_eq!(obstacle(&row, &game), Some(Obstacle::WrongKind));
    row.spell = None;
    assert_eq!(obstacle(&row, &game), Some(Obstacle::NothingChosen));
    row = game.row("exura", 50);
    game.unknown.push("exura");
    assert_eq!(obstacle(&row, &game), Some(Obstacle::NotLearnt));
    let watching = |potion, watches| drink(potion, watches, 50).obstacle(&view(&game, 100, &[]));
    assert_eq!(watching(MANA_POTION, Watched::Life), Some(Obstacle::WrongKind));
    assert_eq!(watching(239, Watched::Life), Some(Obstacle::OtherVocation));
    assert_eq!(watching(23373, Watched::Mana), Some(Obstacle::LowLevel));
    assert!(!nothing().is_on() && Healing { haste: (true, false), ..nothing() }.is_on());
}
