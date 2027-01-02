// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The options with a real file, without a window.

use std::path::PathBuf;

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn stage() -> Stage {
    let given = ["--root", PROJECT].map(str::to_owned);
    Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap()
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("kinetix-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn texts(value: &Value, path: &str) -> String {
    path.split('.').fold(value.clone(), |value, name| value.get(name).cloned().unwrap_or_default()).to_string()
}

/// Everything that a page of the options can change has to exist, and what can be chosen has to be known.
#[test]
fn the_first_options_are_whole() {
    let rules = Rules::read();
    assert_eq!(texts(&rules.options, "light.floors"), "80");
    let Value::Map(choices) = &rules.choices else { panic!("no choices") };
    for (name, list) in choices {
        // The device can be any that this computer has.
        let Value::List(list) = list else {
            assert_eq!((name.as_str(), texts(list, "device")), ("sound", ANYTHING.to_owned()));
            continue;
        };
        assert!(list.contains(rules.options.get(name).unwrap()), "{name}");
    }
    fn each(limits: &Value, options: &Value, name: &str) {
        match limits {
            Value::Map(parts) => parts.iter().for_each(|(name, part)| each(part, options.get(name).unwrap(), name)),
            Value::List(ends) => {
                let [least, most] = [0, 1].map(|end| ends[end].number().unwrap());
                assert!((least..=most).contains(&options.number().unwrap()), "{name}");
            }
            other => panic!("{name}: {other:?}"),
        }
    }
    each(&rules.limits, &rules.options, "");

    let choices = Choices::default();
    assert_eq!((choices.frames, choices.keys.delay, choices.light.ambient), (60, 250, 0.25));
    assert_eq!(choices.frame(), Duration::from_micros(16_667));
    assert!(choices.marks.own.mana && choices.over_map.loot && !choices.log.seconds && choices.vsync);
}

#[test]
fn what_was_changed_is_remembered_and_the_rest_follows_the_client() {
    let kept = Kept::open(Some(folder("options-kept")));
    let mut stage = stage();
    let mut options = Options::open(Some(kept.clone()), &mut stage);
    stage.update();
    options.update(Instant::now(), &stage);
    options.save(&stage);
    assert_eq!(kept.read(OPTIONS), None);

    stage.change("options.own.name", false.into());
    stage.change("options.page", "effects".into());
    stage.change("options.light.ambient", Value::Number(40.0));
    stage.update();
    assert!(!stage.choices.marks.own.name && stage.choices.light.ambient == 0.4);
    let now = Instant::now();
    options.update(now, &stage);
    assert_eq!((options.wake_at(), kept.read(OPTIONS)), (Some(now + REST), None));
    options.update(now + REST, &stage);
    assert_eq!(options.wake_at(), None);
    let expected: Kind = toml::from_str("light = { ambient = 40 }\nown = { name = false }").unwrap();
    assert_eq!(kept.read(OPTIONS), Some(expected));

    let mut again = self::stage();
    Options::open(Some(kept.clone()), &mut again);
    again.update();
    assert_eq!(again.choices, stage.choices);
    assert_eq!(again.text("options.page"), "basic");

    // As they began, nothing has to be kept.
    let first = stage.value("defaults");
    stage.change(OPTIONS, first);
    stage.update();
    options.update(now + REST, &stage);
    options.save(&stage);
    assert_eq!(kept.read(OPTIONS), None);
    std::fs::remove_dir_all(kept.folder().unwrap()).unwrap();
}

#[test]
fn a_file_with_nonsense_only_loses_the_nonsense() {
    let folder = folder("options-nonsense");
    let text = r#"
        [options]
        frames = 9000
        mouse = "telepathy"
        antialiasing = "none"
        fullscreen = "yes"
        vsync = false
        stranger = true
        own = 7
        page = "graphics"
        keyboard = { delay = -5, default-delay = false, turn-alt = true }
        light = { ambient = 1.5, clouds = 0 }
        sound = { device = "Headset", master = 130, music = 0, own = { spells = false }, chat = { shown = false } }
    "#;
    std::fs::write(folder.join("settings.toml"), text).unwrap();
    let mut stage = stage();
    Options::open(Some(Kept::open(Some(folder.clone()))), &mut stage);
    std::fs::remove_dir_all(folder).unwrap();
    stage.update();
    let expected = Choices {
        frames: 200,
        smoothing: kinetix_render::Smoothing::None,
        vsync: false,
        keys: choices::Keys { delay: 0, turns_with: [true, false, true], ..Choices::default().keys },
        light: Light { clouds: 0.0, ..Choices::default().light },
        ..Choices::default()
    };
    let sound = stage.choices.sound;
    assert_eq!(
        (sound.master, sound.music, sound.ambience, stage.choices.sound_device.as_str()),
        (1.0, 0.0, 1.0, "Headset")
    );
    // The announcements are among the messages of the chat.
    assert!(!sound.own.spells && sound.own.weapons && !sound.raids && !sound.game_messages);
    let expected = Choices { sound, sound_device: "Headset".into(), ..expected };
    assert_eq!(stage.choices, expected);
    assert_eq!((stage.text("options.mouse"), stage.text("options.page")), ("smart".into(), "basic".into()));
    assert!(stage.value("options.stranger") == Value::Nil);
}

#[test]
fn nothing_is_over_who_the_player_does_not_want_to_see() {
    let mut options = Rules::read().options;
    let set = |options: &mut Value, part: &str, name: &str| {
        let Value::Map(parts) = options else { panic!() };
        let Some(Value::Map(part)) = parts.get_mut(part) else { panic!() };
        part.insert(name.into(), false.into());
    };
    set(&mut options, "others", "shown");
    set(&mut options, "over-map", "messages");
    let choices = Choices::read(&options);
    let none = Lines { name: false, health: false, mana: false, harmony: false, marks: false };
    assert_eq!((choices.marks.others, choices.marks.npc_icons), (none, false));
    assert!(choices.marks.own.name && !choices.over_map.loot && choices.over_map.pvp_frames);
}

/// A page that names an option in another way would show it empty, and forget what is chosen.
#[test]
fn the_pages_only_have_options_that_exist() {
    let options = Rules::read().options;
    let mut folders = vec![PathBuf::from(PROJECT).join("interface/windows/settings/options")];
    let mut count = 0;
    while let Some(folder) = folders.pop() {
        for path in std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()) {
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for name in text.split("value=\"{options.").skip(1).map(|rest| rest.split('}').next().unwrap()) {
                let value = name.split('.').try_fold(&options, |value, name| value.get(name));
                assert!(value.is_some(), "{name} in {}", path.display());
                count += 1;
            }
        }
    }
    assert!(count > 50, "{count}");
}

#[test]
fn the_order_of_the_buttons_is_remembered() {
    let folder = folder("options-buttons");
    let open = |stage: &mut Stage| Options::open(Some(Kept::open(Some(folder.clone()))), stage);
    let mut first = stage();
    let mut options = open(&mut first);
    let list = |names: &[&str]| Value::List(names.iter().map(|name| (*name).into()).collect());
    let (shown, hidden) = (
        ["battle", "manage"],
        [
            "unjust-points",
            "skills",
            "spell-list",
            "vip-list",
            "party-list",
            "quest-log",
            "guild",
            "quest-tracker",
            "cyclopedia",
            "highscores",
            "bestiary-tracker",
            "task-board",
            "bosstiary",
            "boss-slots",
            "bosstiary-tracker",
            "prey",
            "kill-tracker",
            "imbuement-tracker",
            "proficiency",
            "reward-wall",
            "social",
            "forge",
            "wheel",
        ],
    );
    first.change("options.button-bar.shown", list(&shown));
    first.change("options.button-bar.hidden", list(&hidden));
    first.update();
    options.update(Instant::now(), &first);
    options.save(&first);

    let mut second = stage();
    open(&mut second);
    // The one that is in none of the lists would come with a newer client.
    assert_eq!(second.value("options.button-bar.shown"), list(&["battle", "manage", "analytics-selector"]));
    assert_eq!(second.value("options.button-bar.hidden"), list(&hidden));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn to_cancel_goes_back_to_what_was_kept_and_not_to_how_it_began() {
    let folder = folder("options-cancel");
    std::fs::write(
        folder.join("settings.toml"),
        "[options]\nframes = 90\nbutton-bar = { shown = [\"battle\"], hidden = [\"skills\"] }",
    )
    .unwrap();
    let mut stage = stage();
    Options::open(Some(Kept::open(Some(folder.clone()))), &mut stage);
    std::fs::remove_dir_all(folder).unwrap();
    stage.update();
    let kept = ["options.frames", "options.button-bar.hidden"].map(|name| stage.value(name));

    for frames in [30.0, 40.0] {
        stage.open_window(OPTIONS);
        stage.update();
        stage.change("options.frames", Value::Number(frames));
        stage.update();
        stage.click("#options #cancel").unwrap();
        stage.update();
        assert_eq!(["options.frames", "options.button-bar.hidden"].map(|name| stage.value(name)), kept);
    }
    assert_eq!(kept[0], Value::Number(90.0));
}
