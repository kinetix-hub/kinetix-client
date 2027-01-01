// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The real windows, without a graphics card.

use std::path::Path;

use super::*;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

impl Stage {
    /// What is wrong in the interface. The images are of the game and not of the repository, so where there are none
    /// they are not asked for.
    pub fn problem(&self) -> Option<&str> {
        let has_images = Path::new(PROJECT).join("assets/images").is_dir();
        self.interface.problems().find(|problem| has_images || !problem.starts_with("cannot read the image"))
    }
}

fn open(root: &Path, language: &str, (width, height): (u32, u32), scale: f32) -> Stage {
    let root = root.to_string_lossy();
    let given = ["--root", &root, "--language", language, "--open", "skills", "--open", "options"].map(str::to_owned);
    let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
    stage.set_view(width, height, scale);
    stage.update();
    stage
}

fn read(stage: &Stage, path: &str) -> Value {
    stage.store.borrow().get(path).cloned().unwrap_or_default()
}

#[test]
fn every_language_has_every_text() {
    let library = load(Path::new(PROJECT)).unwrap();
    let base = library.locale("en");
    for language in library.languages() {
        assert_eq!(library.locale(language).differences(&base), [""; 0], "{language}");
    }
}

#[test]
fn windows_stay_inside_every_screen_in_every_language() {
    for language in ["en", "pt"] {
        for size in [(1280, 720), (1920, 1080), (3840, 2160)] {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let stage = open(Path::new(PROJECT), language, size, scale);
                let place = format!("{language} {size:?} {scale}");
                for part in ["#skills", "#options", "#ok", "#cancel", "#apply", ".page", "#skills > .header"] {
                    let area = stage.interface.area(part).unwrap();
                    assert!(area.width > 0.0 && area.height > 0.0, "{part} {place}");
                    assert!(area.x >= 0.0 && area.right() <= size.0 as f32, "{part} {place} {area:?}");
                    assert!(area.y >= 0.0 && area.bottom() <= size.1 as f32, "{part} {place} {area:?}");
                }
                let raw = |text: &&str| {
                    text.starts_with("skills.") || text.starts_with("options.") || text.contains("common.")
                };
                assert_eq!(stage.interface.texts().find(raw), None, "{place}");
            }
        }
    }
}

#[test]
fn windows_of_the_account_fit_in_a_small_screen() {
    for language in ["en", "pt"] {
        for (size, scale) in [((1024, 576), 1.0), ((1280, 720), 1.0), ((1280, 720), 1.5), ((1920, 1080), 2.0)] {
            let mut stage = open(Path::new(PROJECT), language, size, scale);
            for (window, parts) in [
                ("login", &["#login", "#email", "#password", "#show-email", "#enter", "#create"][..]),
                ("code", &["#code", "#number", "#code #ok", "#code #cancel"]),
                ("notice", &["#notice", "#notice #ok"]),
                ("characters", &["#characters", "table", "#characters #ok", "#characters #cancel"]),
            ] {
                stage.open_window(window);
                stage.update();
                for part in parts {
                    let place = format!("{part} {language} {size:?} {scale}");
                    let area = stage.interface.area(part).unwrap_or_else(|| panic!("{place}"));
                    assert!(area.width > 0.0 && area.height > 0.0, "{place} {area:?}");
                    assert!(area.x >= 0.0 && area.right() <= size.0 as f32, "{place} {area:?}");
                    assert!(area.y >= 0.0 && area.bottom() <= size.1 as f32, "{place} {area:?}");
                }
                let raw = |text: &&str| text.contains(&format!("{window}.")) || text.contains("common.");
                assert_eq!(stage.interface.texts().find(raw), None, "{language}");
                stage.close(window);
            }
        }
    }
}

#[test]
fn options_are_changed_applied_and_cancelled() {
    let mut stage = open(Path::new(PROJECT), "en", (1280, 720), 1.0);
    let mut click = |selector: &str| {
        stage.click(selector).unwrap();
        stage.update();
        ["options.allow-inspect", "options.mouse"].map(|path| read(&stage, path).to_string())
    };
    assert_eq!(click("option"), ["true", "smart"]);
    assert_eq!(click("#apply"), ["true", "smart"]);
    assert_eq!(click("option"), ["false", "smart"]);
    assert_eq!(click("select .head"), ["false", "smart"]);
    assert_eq!(click("select .item"), ["false", "regular"]);
    assert_eq!(click("#cancel"), ["true", "smart"]);
    assert!(!stage.interface.is_open("options") && stage.interface.is_open("skills"));
}

#[test]
fn a_disabled_option_does_nothing_and_a_slider_follows_the_pointer() {
    let mut stage = open(Path::new(PROJECT), "en", (1280, 720), 1.0);
    // As in a computer without sound.
    stage.change("sound.ready", false.into());
    stage.update();
    let volume = stage.interface.area("#master-volume .track").unwrap();
    for selector in ["#show-arcs", "#master-volume .less", "#master-volume .track"] {
        stage.click(selector).unwrap();
        stage.update();
    }
    assert_eq!(read(&stage, "options.show-arcs"), Value::Bool(false));
    assert_eq!((read(&stage, "options.sound.master"), volume.width > 0.0), (Value::Number(100.0), true));

    stage.click("#advanced").unwrap();
    stage.update();
    assert_eq!((stage.text("options.page"), stage.text("options.group")), ("controls".into(), "controls".into()));
    stage.change("options.page", "effects".into());
    stage.update();
    let track = stage.interface.area("#ambient .track").unwrap();
    stage.interface.pointer_moved(track.x + track.width / 2.0, track.y + 5.0);
    stage.interface.pointer_pressed();
    assert_eq!(read(&stage, "options.light.ambient"), Value::Number(50.0));
    stage.update();
    let handle = stage.interface.area("#ambient .handle").unwrap();
    assert!((handle.x + handle.width / 2.0 - track.x - track.width / 2.0).abs() < 2.0, "{handle:?} {track:?}");
    stage.interface.pointer_moved(5000.0, 0.0);
    assert_eq!(read(&stage, "options.light.ambient"), Value::Number(100.0));
    stage.interface.pointer_released();
}

#[test]
fn every_page_of_the_options_is_whole() {
    for language in ["en", "pt"] {
        let mut stage = open(Path::new(PROJECT), language, (1280, 720), 1.0);
        for page in ["basic", "controls", "interface", "hud", "log", "over-map", "action-bars", "buttons", "graphics"]
            .into_iter()
            .chain([
                "effects",
                "sound",
                "battle-sounds",
                "ui-sounds",
                "other",
                "gameplay",
                "help",
                "hotkeys",
                "button-hotkeys",
                "custom-hotkeys",
                "addons",
            ])
        {
            stage.change("options.advanced", (page != "basic").into());
            stage.change("options.page", page.into());
            stage.update();
            stage.update();
            stage.paint(|_| {});
            assert_eq!(stage.text("options.page"), page);
            assert_eq!(stage.interface.texts().find(|text| text.contains("options.")), None, "{language} {page}");
            assert_eq!(stage.problem(), None, "{language} {page}");
        }
        // Without the advanced ones there is only the first page.
        stage.change("options.page", "effects".into());
        stage.change("options.advanced", false.into());
        stage.update();
        assert_eq!(stage.text("options.page"), "basic");
    }
}

#[test]
fn the_player_is_warned_of_a_keyboard_that_does_not_wait() {
    let mut stage = open(Path::new(PROJECT), "en", (1280, 720), 1.0);
    let mut warned = |is_default: bool, delay: u32| {
        stage.change("options.keyboard.default-delay", is_default.into());
        stage.change("options.keyboard.delay", delay.into());
        stage.update();
        (stage.text("options.keyboard.warning"), stage.choices.keys.delay)
    };
    assert_eq!(warned(true, 10), ("none".into(), 250));
    assert_eq!(warned(false, 10), ("very-short".into(), 10));
    assert_eq!(warned(false, 249), ("short".into(), 249));
    assert_eq!(warned(false, 600), ("none".into(), 600));
}

#[test]
fn the_language_changes_with_the_windows_open() {
    let mut stage = open(Path::new(PROJECT), "en", (1920, 1080), 1.0);
    assert!(stage.interface.texts().any(|text| text == "27,544,600"));
    stage.click("#language .head").unwrap();
    stage.update();
    // The second of the list.
    let first = stage.interface.area("#language .item").unwrap();
    stage.interface.pointer_moved(first.x + 5.0, first.bottom() + 5.0);
    stage.interface.pointer_pressed();
    stage.interface.pointer_released();
    stage.update();
    for text in ["27.544.600", "Habilidades", "Opções"] {
        assert!(stage.interface.texts().any(|shown| shown == text), "{text}");
    }
}

#[test]
fn a_mistake_in_a_file_keeps_what_was_on_the_screen() {
    let folder = std::env::temp_dir().join(format!("kinetix-reload-{}", std::process::id()));
    let project = Path::new(PROJECT);
    for part in ["interface", "locales", "tests/screens"] {
        copy(&project.join(part), &folder.join(part));
    }
    let mut stage = open(&folder, "en", (1280, 720), 1.0);
    let button = folder.join("interface/components/button/button.css");
    let good = std::fs::read_to_string(&button).unwrap();

    std::fs::write(&button, good.replace("height: 20px", "hight: 40px")).unwrap();
    stage.reload();
    stage.update();
    assert_eq!(stage.interface.area("#ok").unwrap().height, 20.0);
    let shown = stage.interface.texts().find(|text| text.contains("hight")).unwrap().to_owned();
    assert!(shown.starts_with("components/button/button.css:5:") && shown.contains("did you mean 'height'"), "{shown}");

    std::fs::write(&button, good.replace("height: 20px", "height: 40px")).unwrap();
    stage.reload();
    stage.update();
    assert_eq!(stage.interface.area("#ok").unwrap().height, 40.0);
    assert!(!stage.interface.is_open("file-errors"));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Files cut at any point or with any letter changed give an error or a window, never a stop.
#[test]
fn broken_files_never_stop_the_client() {
    let files = [
        "interface/components/select/select.ui",
        "interface/components/select/select.css",
        "interface/windows/settings/options/options.ui",
        "interface/windows/settings/options/options.css",
        "locales/en/options.toml",
    ];
    // Each one breaks in its own copy, so they do not wait for each other.
    std::thread::scope(|threads| {
        for (number, file) in files.into_iter().enumerate() {
            threads.spawn(move || break_everywhere(number, file));
        }
    });
}

fn break_everywhere(number: usize, file: &str) {
    let folder = std::env::temp_dir().join(format!("kinetix-broken-{}-{number}", std::process::id()));
    let project = Path::new(PROJECT);
    copy(&project.join("interface"), &folder.join("interface"));
    copy(&project.join("locales"), &folder.join("locales"));
    let path = folder.join(file);
    let good = std::fs::read(&path).unwrap();
    for at in (0..good.len()).step_by(good.len() / 25 + 1) {
        std::fs::write(&path, &good[..at]).unwrap();
        let _ = load(&folder);
        for letter in [b'{', b'"', 0xff] {
            let mut bad = good.clone();
            bad[at] = letter;
            std::fs::write(&path, bad).unwrap();
            let _ = load(&folder);
        }
    }
    std::fs::write(&path, good).unwrap();
    assert!(load(&folder).is_ok());
    std::fs::remove_dir_all(&folder).unwrap();
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target)
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Whoever makes a component also shows it, with its states.
#[test]
fn every_component_is_in_the_page_of_components() {
    let page = std::fs::read_to_string(Path::new(PROJECT).join("interface/windows/tools/components/components.ui"));
    let page = page.unwrap();
    for folder in std::fs::read_dir(Path::new(PROJECT).join("interface/components")).unwrap() {
        let folder = folder.unwrap();
        let name = folder.file_name().to_string_lossy().into_owned();
        assert!(folder.path().join(format!("{name}.example.ui")).is_file(), "{name} has no example");
        assert!(page.contains(&format!("<{name}-example />")), "{name} is not in the page");
    }
}

fn open_page(page: &str) -> Stage {
    let mut stage = open(Path::new(PROJECT), "en", (1280, 720), 1.0);
    stage.close("skills");
    stage.close("options");
    stage.change("examples.page", Value::Text(page.into()));
    stage.open_window("components");
    stage.update();
    stage
}

#[test]
fn a_number_is_typed_and_kept_between_its_limits() {
    let mut stage = open_page("entry");
    let mut type_in = |text: &str| {
        stage.click("stepper > .number").unwrap();
        stage.interface.select_all();
        stage.interface.write(text);
        stage.update();
        let typed = read(&stage, "examples.amount");
        stage.interface.key(kinetix_ui::Key::Enter, false);
        stage.update();
        (typed, read(&stage, "examples.amount"))
    };
    let number = Value::Number;
    assert_eq!(type_in("4x2"), (number(42.0), number(42.0)));
    assert_eq!(type_in("999"), (number(100.0), number(100.0)));
    assert_eq!(type_in("0"), (number(100.0), number(1.0)));
    assert_eq!(type_in(""), (number(1.0), number(1.0)));
}

#[test]
fn a_button_that_is_held_keeps_going_until_the_limit() {
    let mut stage = open_page("entry");
    let more = stage.interface.area("stepper > icon-button:disabled");
    assert_eq!(more, None);
    // The fourth part of it, from the left: least, less, number, more, most.
    let whole = stage.interface.area("stepper").unwrap();
    stage.interface.pointer_moved(whole.x + 100.0, whole.y + 10.0);
    let mut now = std::time::Instant::now();
    stage.interface.pointer_pressed();
    let first = stage.interface.tick(now).unwrap();
    assert_eq!((first - now).as_millis(), 350);
    for _ in 0..200 {
        now += std::time::Duration::from_millis(60);
        stage.interface.tick(now);
        stage.update();
    }
    assert_eq!(read(&stage, "examples.amount"), Value::Number(100.0));
    stage.interface.pointer_released();
    assert!(stage.interface.area("stepper > icon-button:disabled").is_some());
    stage.interface.pointer_moved(whole.x + 30.0, whole.y + 10.0);
    stage.interface.pointer_pressed();
    stage.interface.pointer_released();
    assert_eq!(read(&stage, "examples.amount"), Value::Number(99.0));
}

#[test]
fn what_is_under_a_resting_pointer_is_explained() {
    let mut stage = open_page("action");
    let start = std::time::Instant::now();
    let after = |milliseconds| start + std::time::Duration::from_millis(milliseconds);
    let area = stage.interface.area("hint-example label").unwrap();
    stage.interface.pointer_moved(area.x + 5.0, area.y + 5.0);
    assert_eq!(stage.interface.tick(start), Some(after(500)));
    assert_eq!(stage.interface.area("hint"), None);
    assert_eq!(stage.interface.tick(after(500)), None);
    stage.update();
    let hint = stage.interface.area("hint").unwrap();
    assert!(hint.bottom() <= area.y + 5.0 && hint.width > 100.0, "{hint:?}");
    // It goes away when the pointer moves, and comes back when it rests again.
    stage.interface.pointer_moved(area.x + 9.0, area.y + 5.0);
    assert_eq!(stage.interface.tick(after(600)), Some(after(1100)));
    assert_eq!(stage.interface.area("hint"), None);
    // The mark of help does not wait.
    let help = stage.interface.area("help-example help").unwrap();
    stage.interface.pointer_moved(help.x + 5.0, help.y + 5.0);
    stage.interface.tick(after(700));
    stage.update();
    assert!(stage.interface.area("hint").is_some());
    stage.interface.pointer_pressed();
    assert_eq!(stage.interface.area("hint"), None);
}

#[test]
fn a_menu_opens_where_the_pointer_is_and_answers_who_asked() {
    let mut stage = open_page("organize");
    let right_click = |stage: &mut Stage, x: f32, y: f32| {
        stage.interface.pointer_moved(x, y);
        stage.interface.pointer_pressed_right();
        stage.interface.pointer_released_right();
        // Even if it leaves the window before the menu is there.
        stage.interface.pointer_left();
        stage.update();
        stage.update();
    };
    let frame = stage.interface.area("frame .caption").unwrap();
    right_click(&mut stage, frame.x + 20.0, frame.y + 5.0);
    let menu = stage.interface.area("#context-menu").unwrap();
    assert_eq!((menu.x, menu.y), (frame.x + 20.0, frame.y + 5.0));
    // What is off does not answer.
    stage.click(".entry:disabled").unwrap();
    stage.update();
    assert!(stage.interface.is_open("context-menu"));
    let second = stage.interface.area(".entry:even .face").unwrap();
    stage.interface.pointer_moved(second.x + 30.0, second.y + 5.0);
    stage.interface.pointer_pressed();
    stage.interface.pointer_released();
    stage.update();
    assert_eq!(read(&stage, "examples.choice"), Value::Text("two".into()));
    assert!(!stage.interface.is_open("context-menu"));

    right_click(&mut stage, frame.x + 20.0, frame.y + 5.0);
    assert!(stage.interface.key(kinetix_ui::Key::Escape, false));
    assert!(!stage.interface.is_open("context-menu"));

    // The one of a field is of the client.
    stage.change("examples.page", Value::Text("entry".into()));
    stage.update();
    let field = stage.interface.area("input-example").unwrap();
    right_click(&mut stage, field.x + 5.0, field.y + 5.0);
    let texts: Vec<_> = stage.interface.texts().collect();
    let menu = stage.interface.area("#context-menu").unwrap();
    let keys = stage.interface.area(".entry:even .shortcut").unwrap();
    assert!(keys.right() <= menu.right() && keys.x >= menu.x + 60.0, "{keys:?} {menu:?}");
    assert!(texts.contains(&"Select all") && texts.contains(&"Ctrl+V"), "{texts:?}");
    stage.interface.pointer_moved(5.0, 5.0);
    stage.interface.pointer_pressed();
    assert!(!stage.interface.is_open("context-menu"));
}

fn point(stage: &mut Stage, selector: &str) {
    let area = stage.interface.area(selector).unwrap();
    stage.interface.pointer_moved(area.x + 3.0, area.y + 3.0);
    stage.update();
}

fn press(stage: &mut Stage, selector: &str) {
    point(stage, selector);
    stage.interface.pointer_pressed();
    stage.interface.pointer_released();
    stage.update();
}

fn inspected(stage: &Stage, part: &str) -> String {
    stage.text(&format!("inspector.element.{part}"))
}

/// Every text inside a part of what the inspector says, one after the other.
fn words(value: &Value) -> String {
    match value {
        Value::List(list) => list.iter().map(words).collect(),
        Value::Map(map) => map.values().map(words).collect(),
        value => format!("{value};"),
    }
}

#[test]
fn the_inspector_says_where_an_element_comes_from() {
    let mut stage = open(Path::new(PROJECT), "en", (1280, 720), 1.0);
    assert_eq!(read(&stage, "inspector.element"), Value::Nil);
    stage.open_window("inspector");
    stage.update();
    point(&mut stage, "#cancel");
    assert!(inspected(&stage, "source").starts_with("windows/settings/options/options.ui:"));
    // The press that chooses does nothing else.
    press(&mut stage, "#cancel");
    assert!(stage.interface.is_open("options"));
    let chosen = (inspected(&stage, "name"), inspected(&stage, "source"));
    assert!(!stage.is_true("inspector.choosing"));
    // After it the windows work again, and what was chosen stays.
    point(&mut stage, "#skills > .header");
    assert_eq!((inspected(&stage, "name"), inspected(&stage, "source")), chosen);
    let rules = words(&read(&stage, "inspector.element.rules"));
    assert!(rules.contains("components/button/button.css:"), "{rules}");
    assert!(rules.contains("var(") || rules.contains('#'), "{rules}");
    // Reading the files again finds the same element.
    stage.reload();
    stage.update();
    assert_eq!((inspected(&stage, "name"), inspected(&stage, "source")), chosen);
    press(&mut stage, "#cancel");
    assert!(!stage.interface.is_open("options"));
    stage.update();
    assert_eq!(read(&stage, "inspector.element"), Value::Nil);
    stage.interface.close("inspector");
    stage.update();
    assert!(!stage.is_true("inspector.choosing"));
}

#[test]
fn the_inspector_goes_to_what_is_around_and_never_shows_a_password() {
    let mut stage = open(Path::new(PROJECT), "pt", (1280, 720), 1.0);
    stage.open_window("login");
    stage.change("secret.password", Value::Text("hunter2".into()));
    stage.open_window("inspector");
    stage.update();
    // The login takes the keyboard and the mouse, and the inspector works over it.
    press(&mut stage, "#password");
    let said = words(&read(&stage, "inspector.element"));
    assert!(said.contains("secret.password;") && said.contains("***;") && !said.contains("hunter2"), "{said}");
    press(&mut stage, "#choose");
    press(&mut stage, "#email");
    let said = words(&read(&stage, "inspector.element.data"));
    assert!(said.contains("login.email;") && !said.contains("ana@example.com"), "{said}");
    let before = inspected(&stage, "number");
    press(&mut stage, "#inspector .step");
    assert_ne!(inspected(&stage, "number"), before);
    assert_eq!(inspected(&stage, "name"), stage.text("inspector.element.above.0.name"));
    press(&mut stage, "#choose");
    assert!(stage.is_true("inspector.choosing"));
    // It never looks at itself.
    let before = inspected(&stage, "number");
    point(&mut stage, "#inspector .header");
    assert_eq!(inspected(&stage, "number"), before);
}

#[test]
fn a_press_that_comes_all_at_once_acts_after_the_choice() {
    let mut stage = open(Path::new(PROJECT), "pt", (1280, 720), 1.0);
    stage.open_window("inspector");
    stage.update();
    let area = stage.interface.area("#cancel").unwrap();
    for is_open in [true, false] {
        stage.interface.pointer_moved(area.x + area.width / 2.0, area.y + area.height / 2.0);
        stage.interface.pointer_pressed();
        stage.interface.pointer_released();
        stage.interface.pointer_left();
        stage.update();
        stage.update();
        assert_eq!(stage.interface.is_open("options"), is_open, "{}", words(&read(&stage, "inspector")));
        assert!(!stage.is_true("inspector.choosing"));
    }
}

#[test]
fn the_map_can_have_only_whole_sizes() {
    let size = |width: f32, is_whole| {
        let place = map::place(Rect::new(0.0, 0.0, width, 5000.0), is_whole);
        (place.width / map::SEEN.width * 100.0).round() as u32
    };
    let own = map::SEEN.width;
    assert_eq!([size(own * 1.7, false), size(own * 1.7, true), size(own * 2.0, true)], [170, 100, 200]);
    assert_eq!([size(own * 0.8, true), size(own * 0.4, true)], [50, 40]);
}

/// The keyboard is of the game while they are open, and the key is for the one in the front.
#[test]
fn escape_closes_the_window_in_the_front() {
    let mut stage = open(Path::new(PROJECT), "en", (1366, 768), 1.0);
    stage.close("options");
    // From another page of it, the key goes back to this one.
    stage.change("market-choice.page", Value::Text("offers".into()));
    stage.open_window("quest-log");
    stage.update();
    for name in ["blessings", "manage-containers", "cyclopedia", "market", "stash", "store", "guild", "options"] {
        stage.open_window(name);
        stage.update();
        assert!(stage.interface.escape(), "{name}");
        stage.update();
        assert!(!stage.interface.is_open(name), "{name}");
    }
    assert!(stage.interface.escape() && stage.interface.is_open("quest-log"));
    stage.update();
    assert!(!stage.interface.is_open("quest-log") && !stage.interface.escape());
}

/// A script that changes something else only fails when the player gets there.
#[test]
fn the_windows_only_change_what_they_can() {
    let mut folders = vec![Path::new(PROJECT).join("interface")];
    let mut count = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|kind| kind == "luau") {
                let source = std::fs::read_to_string(&path).unwrap();
                for changed in source.split("state.set(\"").skip(1) {
                    let area = changed.split(['.', '"']).next().unwrap();
                    assert!(WRITABLE.contains(&area), "{}: {area}", path.display());
                    count += 1;
                }
            }
        }
    }
    assert!(count > 50, "{count}");
}
