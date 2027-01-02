// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::thread;
use std::time::Instant;

use super::*;
use crate::arguments::Arguments;

fn stage() -> Stage {
    let given = ["--root", concat!(env!("CARGO_MANIFEST_DIR"), "/../..")].map(str::to_owned);
    Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap()
}

fn kept(name: &str) -> (std::path::PathBuf, Kept) {
    let folder = std::env::temp_dir().join(format!("kinetix-crash-{name}-{}", std::process::id()));
    (folder.clone(), Kept::open(Some(folder)))
}

#[test]
fn who_the_player_is_does_not_go_with_the_report() {
    let names = ["C:\\Users\\Ana Maria", "ana@example.com", "Ana Maria"].map(str::to_owned);
    let log = "C:\\Users\\Ana Maria\\x.toml and C:/Users/Ana Maria/y \"C:\\\\Users\\\\Ana Maria\\\\z\" D:\\Ana Maria ana@example.com";
    let told = without_names(log, &names);
    assert!(!told.contains("Ana") && !told.contains("ana@"), "{told}");
    assert!(told.contains("x.toml"));
}

#[test]
fn the_report_is_shown_once_and_without_an_address_it_is_not_sent() {
    let (folder, kept) = kept("once");
    let mut stage = stage();
    CrashReport::open(&kept, None, &mut stage);
    assert!(!stage.interface.is_open(WINDOW));

    Report::new("code 0xC0000005", Duration::from_secs(9), "drawing".into()).keep(&kept).unwrap();
    let mut crash = CrashReport::open(&kept, None, &mut stage);
    assert!(stage.interface.is_open(WINDOW) && stage.text("crash.about").ends_with("after 9 s\ncode 0xC0000005"));
    stage.change(ASKED, "send".into());
    crash.update(&mut stage, || {});
    assert!(crash.sending.is_none() && stage.interface.is_open(WINDOW));

    stage.close(WINDOW);
    CrashReport::open(&kept, None, &mut stage);
    assert!(!stage.interface.is_open(WINDOW));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn only_what_the_player_sends_reaches_the_site() {
    let site = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/reports", site.local_addr().unwrap());
    let heard = thread::spawn(move || {
        let (mut player, _) = site.accept().unwrap();
        let (mut heard, mut part) = (String::new(), [0; 4096]);
        while !heard.ends_with('}') {
            let count = player.read(&mut part).unwrap();
            heard += std::str::from_utf8(&part[..count]).unwrap();
        }
        player.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n").unwrap();
        heard
    });
    let (folder, kept) = kept("sent");
    Report::new("signal 11", Duration::from_secs(1), "the end".into()).keep(&kept).unwrap();
    let mut stage = stage();
    let mut crash = CrashReport::open(&kept, Some(&address), &mut stage);
    crash.update(&mut stage, || {});
    assert!(crash.sending.is_none(), "nobody asked yet");
    stage.change(COMMENT, " I opened a bag ".into());
    stage.change(ASKED, "send".into());
    crash.update(&mut stage, || {});
    assert!(!stage.interface.is_open(WINDOW));
    let heard = heard.join().unwrap();
    assert!(heard.contains(r#""comment":"I opened a bag""#) && heard.contains(r#""log":"the end""#), "{heard}");
    let start = Instant::now();
    while !stage.interface.is_open("notice") && start.elapsed() < Duration::from_secs(10) {
        crash.update(&mut stage, || {});
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(stage.text("notice.about"), "report-sent");
    std::fs::remove_dir_all(folder).unwrap();
}
