// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::io::Write as _;

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;

const MANIFEST: &str = "id = 'mine'\nname = 'Mine'\nversion = '1'\nauthor = 'Ana'\napi = 1\n";

fn packed(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        archive.start_file(*name, SimpleFileOptions::default()).unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

/// The folder of a player, which goes away with the test.
struct Player(PathBuf, Places);

impl Player {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("kinetix-package-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let places = Places::of(&folder);
        Self(folder, places)
    }

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.0.join(path)).ok()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_new_version_takes_the_place_and_the_old_one_is_kept() {
    let player = Player::new("new");
    for version in ["one", "two"] {
        let files = [("mine/addon.toml", MANIFEST.as_bytes()), ("mine/locales/en.toml", version.as_bytes())];
        player.1.install(&packed(&files), "mine", |_| true).unwrap();
    }
    assert_eq!(player.read("addons/mine/locales/en.toml").as_deref(), Some("two"));
    assert_eq!(player.read("addons-replaced/mine/locales/en.toml").as_deref(), Some("one"));

    player.1.remove("mine").unwrap();
    assert!(!player.1.has("mine"));
    assert_eq!(player.read("addons-replaced/mine/locales/en.toml").as_deref(), Some("two"));
}

#[test]
fn one_that_is_not_good_leaves_the_old_one() {
    let player = Player::new("bad");
    let good = [("mine/addon.toml", MANIFEST.as_bytes())];
    player.1.install(&packed(&good), "mine", |_| true).unwrap();

    let large = vec![0; MOST_BYTES as usize + 1];
    let bad: [&[(&str, &[u8])]; 5] = [
        &[("mine/addon.toml", b"id = 'other'")],
        &[("mine/main.luau", b"")],
        &[good[0], ("mine/../../escaped.toml", b"")],
        &[good[0], ("mine/a.txt", b""), ("mine/A.txt", b"")],
        &[good[0], ("mine/large.txt", &large)],
    ];
    for files in bad {
        assert!(player.1.install(&packed(files), "mine", |_| true).is_err());
    }
    assert!(player.1.install(&packed(&good), "mine", |_| false).is_err());
    assert!(player.1.install(b"not a zip", "mine", |_| true).is_err());
    assert_eq!(player.read("addons/mine/addon.toml").as_deref(), Some(MANIFEST));
    assert!(!player.0.join("addons-coming/mine").exists() && !player.0.join("escaped.toml").exists());
}

#[test]
fn only_simple_names_below_its_folder_are_accepted() {
    for name in ["mine/addon.toml", "mine/LICENSE", "mine/images/a-1_b.png", "mine/a.b.css"] {
        assert!(parts_of(name, "mine").is_some(), "{name}");
    }
    for name in [
        "addon.toml",
        "other/addon.toml",
        "mineral/a.css",
        "/mine/a.css",
        "mine/",
        "mine//a.css",
        "mine/../a.css",
        "mine/..\\a.css",
        "mine/C:a.css",
        "mine/a.exe",
        "mine/a.dll",
        "mine/run",
        "mine/.css",
        "mine/con.css",
        "mine/COM1.css",
        "mine/a.css.",
        "mine/a.css:b.css",
        "mine/a/b/c/d.css/e.css",
        "mine/\u{e9}.css",
    ] {
        assert!(parts_of(name, "mine").is_none(), "{name}");
    }
}
