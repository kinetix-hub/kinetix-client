// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::arguments::Arguments;

const TOLD: &str = r#"{ "version": "9.0.0", "page": "https://example.com/new", "notes": { "en": "Faster." },
    "installers": { "windows-x64": { "address": "http://127.0.0.1:9/new.exe", "size": 3000000, "sha256": "00" },
                    "linux-x64": { "address": "http://127.0.0.1:9/new", "size": 3000000, "sha256": "00" } } }"#;

fn stage() -> Stage {
    let given = ["--root", concat!(env!("CARGO_MANIFEST_DIR"), "/../..")].map(str::to_owned);
    Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap()
}

fn found(place: Option<&str>) -> NewVersion {
    let folder = std::env::temp_dir().join(format!("kinetix-new-version-{}", std::process::id()));
    let found = serde_json::from_str(TOLD).unwrap();
    NewVersion { folder: Some(folder), place: place.map(PathBuf::from), found: Some(found), ..NewVersion::default() }
}

#[test]
fn it_waits_until_the_player_is_free_and_is_told_once() {
    let (mut stage, mut new) = (stage(), found(Some("here")));
    new.update(false, &mut stage, || {});
    assert!(!stage.interface.is_open(WINDOW));
    new.update(true, &mut stage, || {});
    assert!(stage.interface.is_open(WINDOW) && stage.is_true("update.can-install"));
    assert_eq!((stage.text("update.version"), stage.text("update.notes")), ("9.0.0".into(), "Faster.".into()));

    stage.close(WINDOW);
    for _ in 0..2 {
        new.update(true, &mut stage, || {});
    }
    assert!(!stage.interface.is_open(WINDOW) && new.found.is_none());
}

#[test]
fn a_client_that_nobody_installed_only_shows_the_page() {
    let (mut stage, mut new) = (stage(), found(None));
    new.update(true, &mut stage, || {});
    assert!(stage.is_true("update.has-page") && !stage.is_true("update.can-install"));
    stage.change(ASKED, "install".into());
    new.update(true, &mut stage, || {});
    assert!(new.download.is_none());
}

#[test]
fn one_that_does_not_come_leaves_the_client_as_it_was() {
    let (mut stage, mut new) = (stage(), found(Some("here")));
    new.update(true, &mut stage, || {});
    stage.change(ASKED, "install".into());
    let start = Instant::now();
    while !stage.interface.is_open("notice") {
        assert!(start.elapsed() < Duration::from_secs(20));
        new.update(true, &mut stage, || {});
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!new.is_installing() && !stage.interface.is_open(WINDOW));
}

#[test]
fn only_pages_of_the_web_are_opened() {
    assert!(is_page("https://example.com"));
    assert!(!["", "http://example.com", "file:///C:/x.exe", "C:\\x.exe"].into_iter().any(is_page));
}
