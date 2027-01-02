// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::arguments::Arguments;

const OFFER: &str = r#"{ "id": "quick-phrases", "name": "Quick Phrases", "version": "9.0.0", "author": "Ana", "api": 1,
    "permissions": ["act.chat"], "about": { "en": "Says things." }, "page": "https://example.com/code",
    "file": { "address": "http://127.0.0.1:9/a.zip", "size": 2048, "sha256": "00" } }"#;

fn ready() -> (Stage, Shelf) {
    let given = ["--root", concat!(env!("CARGO_MANIFEST_DIR"), "/../..")].map(str::to_owned);
    let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
    let folder = std::env::temp_dir().join(format!("kinetix-shelf-{}", std::process::id()));
    stage.open_addons(None);
    let key = kinetix_net::UpdateKey::from_hex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
    let channel = Channel { address: "http://127.0.0.1:9/addons.json".into(), key: key.unwrap() };
    let mut shelf = Shelf::open(Some(channel), &Kept::open(Some(folder)), &mut stage);
    shelf.offers = vec![serde_json::from_str(OFFER).unwrap()];
    shelf.look = Look::Ready;
    shelf.show(&mut stage);
    stage.open_window(WINDOW);
    (stage, shelf)
}

fn wait(stage: &mut Stage, shelf: &mut Shelf, is_done: impl Fn(&Stage, &Shelf) -> bool) {
    let start = std::time::Instant::now();
    while !is_done(stage, shelf) {
        assert!(start.elapsed().as_secs() < 20);
        shelf.update(stage, || {});
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn an_addon_with_another_version_can_be_updated_but_the_one_of_the_client_not_removed() {
    let (stage, shelf) = ready();
    let Value::Map(shown) = shelf.described(&shelf.offers[0], "pt", stage.addons()) else { panic!() };
    // There is no text in Portuguese.
    assert_eq!((&shown["state"], &shown["about"]), (&"other".into(), &"Says things.".into()));
    assert_eq!((&shown["can-install"], &shown["can-remove"]), (&Value::Bool(true), &Value::Bool(false)));
}

#[test]
fn one_that_does_not_come_is_told() {
    let (mut stage, mut shelf) = ready();
    stage.change(INSTALL, "quick-phrases".into());
    shelf.update(&mut stage, || {});
    assert!(shelf.coming.is_some());
    wait(&mut stage, &mut shelf, |stage, _| stage.interface.is_open("notice"));
    assert!(shelf.coming.is_none());
}

#[test]
fn the_list_is_asked_for_each_time_that_the_window_opens() {
    let (mut stage, mut shelf) = ready();
    stage.close(WINDOW);
    shelf.update(&mut stage, || {});
    assert!(shelf.look == Look::Closed && shelf.asking.is_none());
    stage.open_window(WINDOW);
    shelf.update(&mut stage, || {});
    assert_eq!(stage.text("gallery.look"), "waiting");
    wait(&mut stage, &mut shelf, |stage, _| stage.text("gallery.look") == "failed");
}
