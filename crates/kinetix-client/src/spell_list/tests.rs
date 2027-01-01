// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::{Player, SpellChange, Standing};

use super::*;
use crate::arguments::Arguments;
use crate::settings::Kept;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Number, name, words, group, whether it is a rune, vocations, level, and premium.
type Given = (u16, &'static str, &'static str, &'static str, bool, &'static str, u32, bool);

const GIVEN: [Given; 5] = [
    (1, "Light Healing", "exura", "HEALING", false, r#""Druid", "Paladin""#, 8, false),
    (6, "Haste", "utani hur", "SUPPORT", false, r#""Druid", "Sorcerer""#, 14, true),
    (21, "Sudden Death Rune", "adori gran mort", "ATTACK", true, r#""Sorcerer""#, 45, false),
    (80, "Berserk", "exori", "ATTACK", false, r#""Knight""#, 35, true),
    (166, "Practise Healing", "exura infir", "HEALING", false, "", 1, false),
];

struct Seen {
    stage: Stage,
    state: State,
    list: SpellList,
    layouts: Layouts,
}

impl Seen {
    fn new(kept: Option<Kept>) -> Self {
        let given = ["--root", PROJECT, "--language", "en"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let one = |(id, name, words, group, is_rune, vocations, level, premium): Given| {
            format!(
                r#"{{"spellid": {id}, "name": "{name}", "formulaWithoutParams": "{words}", "parameterHints": null,
                "spellGroupPrimary": "SPELLGROUP_{group}", "spellGroupSecondary": "SPELLGROUP_NONE", "iconIndex": {id},
                "isRune": {is_rune}, "runeParams": {{"runeType": 3155, "spellGroupPrimary": "SPELLGROUP_ATTACK"}}, "minimumCasterLevel": {level}, "castCostMana": 20,
                "castCostSoulPoints": 0, "cooldownSelf": 90, "cooldownPrimaryGroup": 1, "crossHairTarget": false,
                "allowedVocations": [{vocations}], "premium": {premium}}}"#
            )
        };
        let spells = Spells::read(&format!("[{}]", GIVEN.map(one).join(","))).unwrap();
        let mut new =
            Self { stage, state: State::default(), list: SpellList::new(spells.into()), layouts: Layouts::new(kept) };
        new.list.open(&mut new.stage, &new.layouts);
        new.stage.open_window(WINDOW);
        new.step();
        new
    }

    fn step(&mut self) {
        self.stage.update();
        self.list.update(&self.state, &mut self.stage, &self.layouts);
        self.stage.update();
    }

    fn hear(&mut self, message: Message) {
        self.state.apply(&message, &|_| false).unwrap();
        self.list.hear(&message);
        self.step();
    }

    /// Turns what the player clicked in the menu, and tells what is left.
    fn turn(&mut self, names: &[&str]) -> Vec<u16> {
        self.stage.change(TURNED, Value::Map(names.iter().map(|&name| (name.to_owned(), true.into())).collect()));
        self.step();
        self.rows()
    }

    fn rows(&self) -> Vec<u16> {
        let rows = (0..).map(|place| self.stage.number(&format!("{DATA}.rows.{place}.number")));
        rows.map_while(|number| number.map(|number| number as u16)).collect()
    }

    fn about(&self, part: &str) -> String {
        self.stage.text(&format!("{DATA}.about.{part}"))
    }
}

fn sorted(mut ids: Vec<u16>) -> Vec<u16> {
    ids.sort_unstable();
    ids
}

#[test]
fn the_filters_hide_what_the_player_does_not_want() {
    let mut seen = Seen::new(None);
    assert_eq!(sorted(seen.rows()), [1, 6, 21, 80, 166]);
    // What has no vocation is never hidden by them.
    assert_eq!(sorted(seen.turn(&["knight", "sorcerer"])), [1, 6, 166]);
    assert_eq!(sorted(seen.turn(&["healing", "support"])), [21, 80]);
    assert_eq!(seen.turn(&["instant"]), [21]);
    assert_eq!(sorted(seen.turn(&["premium", "rune"])), [1, 166]);
    seen.hear(Message::Player(Player { level: 35, ..Player::default() }));
    assert_eq!(sorted(seen.turn(&["own-level"])), [1, 6, 80, 166]);
    seen.hear(Message::Spells(vec![6]));
    assert_eq!(seen.turn(&["learnt"]), [6]);
    // The own one counts together with the ones that are chosen, also after a promotion.
    seen.hear(Message::Standing(Standing { has_premium: false, vocation: 11, has_shield: false, has_prey: true }));
    assert_eq!(sorted(seen.turn(&["own-vocation", "druid"])), [80, 166]);
    assert_eq!(seen.turn(&["own-vocation", "knight"]), [166]);
    seen.turn(&[]);
    seen.stage.change("spell-list.search", "EXURA".into());
    seen.step();
    assert_eq!(sorted(seen.rows()), [1, 166]);
}

#[test]
fn what_is_hidden_is_remembered_with_the_character() {
    let folder = std::env::temp_dir().join(format!("kinetix-spell-list-{}", std::process::id()));
    let kept = || Some(Kept::open(Some(folder.clone())));
    Seen::new(kept()).turn(&["rune", "learnt"]);
    let seen = Seen::new(kept());
    assert!(
        seen.stage.is_true("layout.spell-list.turned.rune") && seen.stage.is_true("layout.spell-list.turned.learnt")
    );
    assert!(seen.rows().is_empty());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn it_says_all_about_the_chosen_spell() {
    let mut seen = Seen::new(None);
    let first = seen.rows()[0];
    assert_eq!(seen.stage.number("spell-list.chosen"), Some(f64::from(first)));
    seen.stage.change("spell-list.chosen", 1_u32.into());
    seen.step();
    let parts = ["name", "words", "vocation", "group", "type", "wait", "cost", "level", "premium"];
    let told = ["Light Healing", "exura", "Paladin, Druid", "Healing", "Instant", "1min 30s / 1s", "20 / 0", "8", "No"];
    assert_eq!(parts.map(|part| seen.about(part)), told);
    // What the wheel of the character changes is told by the server.
    let change = |part, amount| SpellChange { spell: 1, part, amount };
    let changes = vec![change(SpellPart::Wait, -30_000), change(SpellPart::Mana, -5)];
    seen.hear(Message::SpellChanges(changes));
    assert_eq!((seen.about("wait"), seen.about("cost")), ("1min / 1s".into(), "15 / 0".into()));
    // One that is not seen any more is not the chosen one.
    seen.turn(&["healing"]);
    assert_ne!(seen.stage.number("spell-list.chosen"), Some(1.0));
    seen.turn(&["attack", "healing", "support"]);
    assert_eq!(seen.stage.value("spell-list.about"), Value::Nil);
}

#[test]
fn what_cannot_be_cast_is_dark() {
    let mut seen = Seen::new(None);
    let place = seen.rows().iter().position(|id| *id == 1).unwrap();
    let is_dim = |seen: &Seen| seen.stage.is_true(&format!("spell-list.rows.{place}.dim"));
    assert!(is_dim(&seen));
    seen.hear(Message::Spells(vec![1]));
    seen.hear(Message::Player(Player { level: 8, mana: 20, ..Player::default() }));
    assert!(!is_dim(&seen));
    seen.hear(Message::Player(Player { level: 8, mana: 19, ..Player::default() }));
    assert!(is_dim(&seen));
}

#[test]
fn a_closed_list_costs_nothing_and_a_new_character_has_its_own() {
    let mut seen = Seen::new(None);
    seen.stage.interface.close(WINDOW);
    seen.step();
    assert_eq!(seen.stage.value(DATA), Value::Nil);
    seen.turn(&["rune"]);
    seen.list.close(&mut seen.stage);
    seen.list.open(&mut seen.stage, &seen.layouts);
    seen.stage.open_window(WINDOW);
    seen.step();
    assert_eq!(seen.rows().len(), 5);
}

#[test]
fn a_time_is_written_as_the_official_one() {
    let told = [500, 2_000, 60_000, 90_000, 7_200_000, -5].map(time);
    assert_eq!(told, ["0.5s", "2s", "1min", "1min 30s", "120min", "0s"]);
}
