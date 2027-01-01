// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::{Message, Rates};

use super::*;
use crate::arguments::Arguments;
use crate::settings::Kept;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Seen {
    stage: Stage,
    state: State,
    character: Character,
    layouts: Layouts,
}

impl Seen {
    fn new(language: &str, kept: Option<Kept>) -> Self {
        let given = ["--root", PROJECT, "--open", "skills", "--language", language].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let layouts = Layouts::new(kept);
        let mut character = Character::default();
        character.open(&mut stage, &layouts);
        Self { stage, state: State::default(), character, layouts }
    }

    fn hear(&mut self, player: Player, skills: Skills) {
        for message in [Message::Player(player), Message::Skills(Box::new(skills))] {
            self.state.apply(&message, &|_| false).unwrap();
        }
        self.step();
    }

    fn step(&mut self) {
        self.stage.update();
        self.character.update(&self.state, &mut self.stage, &self.layouts);
        self.stage.update();
    }

    fn shows(&self, text: &str) -> bool {
        self.stage.interface.texts().any(|shown| shown == text)
    }

    fn width(&self, part: &str) -> f32 {
        self.stage.interface.area(part).unwrap_or_else(|| panic!("{part}")).width
    }
}

fn player() -> Player {
    let rates = Rates { base: 100, stamina: 150, ..Rates::default() };
    let small = Player { health: 45, most_health: 180, mana: 30, most_mana: 60, ..Player::default() };
    Player { level: 9, progress: 9_950, free_capacity: 41_099, experience: 1_234_567, rates, stamina: 2_410, ..small }
}

#[test]
fn what_the_server_told_is_what_the_windows_show() {
    let mut seen = Seen::new("en", None);
    let skill = Skill { level: 25, base: 20, loyal: 20, progress: 4_050 };
    let skills = Skills {
        others: [skill; 7],
        attack: (12, 1),
        life_leech: 0.125,
        resistances: vec![(4, -0.05), (200, 0.5), (1, 0.0)],
        ..Skills::default()
    };
    seen.hear(player(), skills);
    for text in ["45/180", "30/60", "1,234,567", "150%", "410", "40:10", "25", "12", "+12.5%", "-5%", "Ice"] {
        assert!(seen.shows(text), "{text}");
    }
    // What is nothing, and an element that does not exist, are not shown.
    for text in ["Dodge", "Momentum", "Fire", "+50%", "3,515"] {
        assert!(!seen.shows(text), "{text}");
    }
    let whole = seen.width("#status-bar .vital") - 2.0;
    assert!((seen.width("#status-bar .life-30") - whole / 4.0).abs() < 1.0);
    seen.stage.point("#skills .line").unwrap();
    seen.stage.update();
    assert!(seen.stage.interface.area("hint").is_some() && seen.shows("You have less than 1 percent to go"));
}

#[test]
fn a_magic_shield_shares_the_bar_of_the_mana() {
    let mut seen = Seen::new("en", None);
    seen.hear(player(), Skills::default());
    assert!(seen.stage.interface.area("#status-bar .shield").is_none_or(|area| area.is_empty()));
    seen.hear(Player { mana_shield: (0, 300), ..player() }, Skills::default());
    assert!(seen.shows("30/60 (0/300"));
    seen.hear(Player { mana_shield: (150, 300), ..player() }, Skills::default());
    let whole = seen.width("#status-bar .vital") - 2.0;
    assert!((seen.width("#status-bar .shield") - whole / 2.0).abs() < 1.0);
}

#[test]
fn no_text_is_missing_in_any_state() {
    for language in ["en", "pt"] {
        let mut seen = Seen::new(language, None);
        let boosts = [(0, 0), (0, 60), (50, 3_601)].map(|(percent, seconds)| Boost { percent, seconds });
        for (number, stamina) in [0, 60, 1_000, 2_500].into_iter().enumerate() {
            let boost = boosts[number % 3];
            let low_level = 10 * number as u16;
            let rates = Rates {
                store: boost,
                daily: boost,
                low_level,
                is_sold: number == 1,
                calendar: low_level,
                base: 0,
                stamina: 50 * low_level / 5,
            };
            let skill = Skill { level: 10, base: 9 + number as u16, loyal: 10, progress: 3_000 * number as u16 };
            let skills = Skills {
                magic: skill,
                flat_bonus: 1,
                attack: (1, number as u8),
                converted: (0.1, 10),
                life_leech: 0.1,
                mana_leech: 0.1,
                critical_chance: 0.1,
                critical_damage: 0.1,
                onslaught: 0.1,
                defense: 1,
                armor: 1,
                mantra: 1,
                mitigation: 0.1,
                dodge: 0.1,
                reflection: 1,
                resistances: (0..11).map(|element| (element, 0.1)).collect(),
                momentum: 0.1,
                transcendence: 0.1,
                amplification: 0.1,
                ..Skills::default()
            };
            seen.hear(Player { stamina, rates, food: low_level, ..player() }, skills);
            let raw = |text: &&str| text.contains("skills.") || text.contains("elements.") || text.contains('{');
            assert_eq!(seen.stage.interface.texts().find(raw), None, "{language}");
            for path in ["rate.store.state", "rate.daily.state", "rate.stamina-state", "food-state", "stamina-state"] {
                assert!(!seen.stage.text(&format!("player.{path}")).is_empty(), "{path}");
            }
        }
    }
    assert_eq!(time(3_601_u16.div_ceil(60)), "1:01".into());
}

#[test]
fn what_the_player_hides_stays_hidden_the_next_time() {
    let folder = std::env::temp_dir().join(format!("kinetix-character-{}", std::process::id()));
    let kept = || Some(Kept::open(Some(folder.clone())));
    let mut seen = Seen::new("en", kept());
    seen.hear(player(), Skills { momentum: 0.1, ..Skills::default() });
    assert!(seen.shows("Momentum"));
    let bars = |seen: &Seen| seen.stage.interface.area("#skills .progress").map_or(0.0, |area| area.width);
    assert!(bars(&seen) > 0.0);
    // The button of the title opens the menu, whose first entry hides every bar.
    seen.stage.click("#skills .menu").unwrap();
    seen.step();
    assert!(seen.shows("Show all Skill Bars"));
    let menu = seen.stage.interface.area("#context-menu").unwrap();
    seen.stage.interface.pointer_moved(menu.x + 20.0, menu.y + 10.0);
    seen.stage.interface.pointer_pressed();
    seen.stage.interface.pointer_released();
    seen.step();
    assert!(bars(&seen) == 0.0);
    seen.stage.change("layout.skills.hidden.misc", Value::Bool(true));
    seen.step();
    assert!(!seen.shows("Momentum"));

    let mut again = Seen::new("en", kept());
    again.hear(player(), Skills { momentum: 0.1, ..Skills::default() });
    assert!(!again.shows("Momentum") && bars(&again) == 0.0);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn nothing_of_a_character_stays_for_the_next() {
    let mut seen = Seen::new("en", None);
    seen.hear(player(), Skills::default());
    seen.character.close(&mut seen.stage);
    seen.stage.update();
    assert_eq!(seen.stage.text("player.level"), "");
    assert!(!seen.stage.interface.is_open("status-bar"));
}

#[test]
fn conditions_are_shown_between_the_bars_or_below_them() {
    let mut seen = Seen::new("en", None);
    seen.hear(player(), Skills::default());
    let place = |seen: &Seen| seen.stage.interface.area("#status-bar condition-bar").unwrap();
    let (below, life) = (place(&seen), seen.stage.interface.area("#status-bar .vital").unwrap());
    assert!(below.width == 103.0 && below.y >= life.bottom(), "{below:?} {life:?}");
    seen.stage.change(COMPACT, Value::Bool(true));
    seen.stage.update();
    assert!(place(&seen).y < life.bottom());
    let marks = 1 << 7 | 1 << 13 | 1 << 4 | 1 << 21 | 1 << 23 | 1 << 63;
    seen.state.apply(&Message::Conditions { marks, taint: 9 }, &|_| false).unwrap();
    seen.step();
    // A block to enter a protection zone says more than the one to leave the game.
    assert_eq!(seen.character.conditions, ["magic-shield", "zone-block", "goshnar-3", "bakragore-9", "hungry"]);
    assert_eq!(seen.width("#status-bar condition-bar"), 103.0);
    assert_eq!(seen.width("#status-bar .goshnar-3"), 9.0);
    seen.state.apply(&Message::Conditions { marks: 0, taint: 200 }, &|_| false).unwrap();
    seen.step();
    assert_eq!(seen.character.conditions, ["hungry"]);
}

#[test]
fn every_condition_has_a_text_and_an_image() {
    let sheet = include_str!("../../../../interface/components/condition-icon/condition-icon.css");
    for language in ["en", "pt"] {
        let seen = Seen::new(language, None);
        for name in conditions::all() {
            let text = seen.stage.interface.translate(&format!("conditions.{name}"), &[]);
            assert!(!text.contains("conditions.") && sheet.contains(&format!(".{name} {{")), "{name}: {text}");
        }
    }
}
