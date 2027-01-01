// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::arguments::Arguments;
use crate::pictures::preview::SIZE;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const SPELLS: &str = r#"[
    {"spellid": 1, "name": "Light Healing", "formulaWithoutParams": "exura", "parameterHints": null,
     "spellGroupPrimary": "SPELLGROUP_HEALING", "spellGroupSecondary": "SPELLGROUP_NONE", "iconIndex": 5, "isRune": false,
     "runeParams": null, "minimumCasterLevel": 8, "castCostMana": 20, "castCostSoulPoints": 0, "cooldownSelf": 1,
     "cooldownPrimaryGroup": 1, "allowedVocations": ["Druid", "Paladin"], "scaling": ["magiclevel"], "mean": 40,
     "damagetype": "DAMAGE_HEALING", "description": "Heals.<BR>A bit."},
    {"spellid": 2, "name": "Haste", "formulaWithoutParams": "utani hur", "parameterHints": null,
     "spellGroupPrimary": "SPELLGROUP_SUPPORT", "spellGroupSecondary": "SPELLGROUP_NONE", "iconIndex": 9, "isRune": false,
     "runeParams": null, "minimumCasterLevel": 14, "castCostMana": 60, "castCostSoulPoints": 0, "cooldownSelf": 2,
     "cooldownPrimaryGroup": 2, "allowedVocations": ["Druid"], "premium": true, "source": "wheelofdestiny"},
    {"spellid": 3, "name": "Great Ice Rune", "formulaWithoutParams": "adori mas frigo", "parameterHints": null,
     "spellGroupPrimary": "SPELLGROUP_SUPPORT", "spellGroupSecondary": "SPELLGROUP_NONE", "iconIndex": 7, "isRune": true,
     "runeParams": {"runeType": 3161, "spellGroupPrimary": "SPELLGROUP_ATTACK", "amount": 4, "mean": 45, "cooldownSelf": 2,
       "cooldownPrimaryGroup": 2, "useMagicLevel": 4, "allowedVocations": ["Knight", "Druid"], "damagetype": "DAMAGE_ICE"},
     "minimumCasterLevel": 30, "castCostMana": 530, "castCostSoulPoints": 3, "cooldownSelf": 2,
     "cooldownPrimaryGroup": 2, "allowedVocations": ["Druid"]}]"#;
const PREVIEWS: &str = r#"{"3": {"spellid": 3, "range": 7, "timestamps": [{"timestamp": 0,
    "actions": [{"action": "fieldEffect", "effectID": 1, "x": 0, "y": 0}]}]}, "1": {"spellid": 1}}"#;

struct Page {
    stage: Stage,
    archive: Archive,
    now: Instant,
}

impl Page {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE] {
            stage.change(path, Value::Nil);
        }
        stage.change("cyclopedia-choice.tab", "archive".into());
        stage.open_window("cyclopedia");
        let files = Files { spells: Spells::read(SPELLS).unwrap().into(), previews: Previews::read(PREVIEWS).unwrap() };
        let mut page =
            Self { stage, archive: Archive { files: Some(files), ..Archive::default() }, now: Instant::now() };
        page.step(None);
        page
    }

    fn step(&mut self, spell: Option<u16>) {
        self.stage.update();
        self.archive.update(self.now, spell, &State::default(), &mut self.stage);
        self.stage.update();
    }

    fn click(&mut self, selector: &str) {
        self.stage.click(selector).unwrap();
        self.step(None);
    }

    fn about(&self, name: &str) -> String {
        self.stage.text(&format!("cyclopedia.archive.about.{name}"))
    }

    fn turn(&mut self, name: &str, is_on: bool) {
        self.stage.change(&choice(&format!("filter.{name}")), is_on.into());
        self.step(None);
    }
}

#[test]
fn tells_what_happens_when_a_rune_is_used_and_how_it_is_made() {
    let mut page = Page::new();
    assert_eq!((page.archive.rows.clone(), page.about("name")), (vec![3, 2, 1], "Great Ice Rune".into()));
    assert_eq!((page.about("cost"), page.about("group")), ("-".into(), "Attack".into()));
    assert_eq!((page.about("made.cost"), page.about("made.group")), ("530 / 3".into(), "Support".into()));
    assert_eq!(
        (page.about("restriction"), page.about("made.restriction")),
        ("Magic Level 4".into(), "Level 30".into())
    );
    assert_eq!((page.about("magic"), page.about("scales")), ("Ice".into(), "-".into()));
    // The scene is as large as its place.
    let scene = page.stage.interface.area(".archive-scene").unwrap();
    let place = page.stage.interface.area(".archive-preview").unwrap();
    assert_eq!((scene.width, scene.height), (SIZE.0 as f32, SIZE.1 as f32));
    assert_eq!((place.width, place.height), (scene.width + 4.0, scene.height + 4.0));
    page.click(".icon.rune");
    assert!(
        page.stage.interface.area(".archive-stats").is_some() && page.stage.interface.area(".archive-scene").is_none()
    );
    // Another window asks for a spell, which has no page for a rune.
    page.step(Some(1));
    assert_eq!((page.about("name"), page.stage.text(&choice("tab"))), ("Light Healing".into(), "combat".into()));
    assert_eq!((page.about("text"), page.about("source")), ("Heals.\nA bit.".into(), "Spell learnt at level 8".into()));
    assert!(
        page.stage.interface.area(".archive-preview").is_none() && page.stage.interface.area(".icon.rune").is_none()
    );
    page.step(Some(2));
    assert_eq!((page.about("source"), page.about("power")), ("Wheel of Destiny".into(), "-".into()));
    page.click("#archive-assign");
    assert_eq!(page.stage.number("cyclopedia-choice.assigned"), Some(2.0));
}

#[test]
fn shows_only_what_the_filter_lets_pass() {
    let mut page = Page::new();
    // The kind of a rune is the one of what it does.
    page.turn("support", false);
    assert_eq!(page.archive.rows, [3, 1]);
    assert!(!page.stage.is_true(&choice("filter.all-groups")));
    page.turn("all-groups", true);
    assert!(page.stage.is_true(&choice("filter.support")) && page.archive.rows.len() == 3);
    page.turn("all-vocations", false);
    assert!(page.archive.rows.is_empty() && page.stage.interface.area(".archive-none").is_some());
    page.turn("paladin", true);
    assert_eq!(page.archive.rows, [1]);
    page.turn("all-vocations", true);
    page.turn("free", false);
    assert_eq!(page.archive.rows, [2]);
    page.turn("free", true);
    for (search, rows) in
        [("rune GREAT", vec![3]), ("frigo adori", vec![3]), ("great adori", vec![]), ("", vec![3, 2, 1])]
    {
        page.stage.change(&choice("search"), search.into());
        page.step(None);
        assert_eq!(page.archive.rows, rows, "{search}");
    }
}

#[test]
fn the_filter_closes_when_the_pointer_leaves_it() {
    let mut page = Page::new();
    page.click(".archive-filter > .caption");
    assert!(page.stage.interface.area(".archive-spells").is_none());
    page.click("archive-filter checkbox");
    assert!(page.stage.is_true(&choice("filter.own-vocation")) && page.stage.is_true(&choice("filters")));
    page.now += LEAVES * 3;
    page.step(None);
    assert!(page.stage.is_true(&choice("filters")));
    page.stage.interface.pointer_moved(5.0, 5.0);
    page.step(None);
    page.now += LEAVES / 2;
    page.step(None);
    assert!(page.stage.is_true(&choice("filters")) && page.archive.wake_at().is_some());
    page.now += LEAVES;
    page.step(None);
    assert!(!page.stage.is_true(&choice("filters")) && page.stage.interface.area(".archive-spells").is_some());
}
