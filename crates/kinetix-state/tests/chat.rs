// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

#![allow(clippy::expect_used, clippy::indexing_slicing, clippy::panic, clippy::unwrap_used)]

use kinetix_protocol::{Message, Speech};
use kinetix_state::{Chat, Tab, Tint, Words};

const NOON: (u8, u8, u8) = (12, 0, 0);
const HELP: Tab = Tab::Channel(7);

fn said(mode: u8, channel: Option<u16>, text: &str) -> Message {
    Message::Speech(Speech { number: 1, who: "Ana".into(), level: 8, mode, at: None, channel, text: text.into() })
}

fn help() -> Message {
    Message::ChannelOpened { channel: 7, name: "Help".into() }
}

fn last(chat: &Chat, tab: &Tab) -> (Tint, Words) {
    let line = chat.channel(tab).unwrap().lines.back().unwrap();
    (line.tint, line.words.clone())
}

fn text(chat: &Chat, tab: &Tab) -> String {
    match last(chat, tab).1 {
        Words::Text(text) | Words::Said { text, .. } => text,
        other => format!("{other:?}"),
    }
}

#[test]
fn each_thing_goes_to_its_tab() {
    let mut chat = Chat::default();
    chat.apply(&said(3, None, "hi"), NOON);
    assert_eq!(text(&chat, &Tab::Local), "HI");
    assert!(!chat.apply(&said(7, Some(7), "lost"), NOON));
    chat.apply(&help(), NOON);
    chat.apply(&said(7, Some(7), "found"), NOON);
    assert_eq!((text(&chat, &HELP), last(&chat, &HELP).0), ("found".into(), Tint::Yellow));
    chat.apply(&said(13, None, "maintenance"), NOON);
    chat.apply(&Message::Text { mode: 31, channel: None, text: "Loot: {3031|gold}".into() }, NOON);
    // Its items keep their numbers, which say the color of each name.
    assert_eq!(last(&chat, &Tab::Log), (Tint::Green, Words::Loot("Loot: {3031|gold}".into())));
    // A failure is only seen on the screen, and a bark only heard.
    assert!(!chat.apply(&Message::Text { mode: 21, channel: None, text: "Sorry.".into() }, NOON));
    assert!(!chat.apply(&said(36, None, "Meep!"), NOON));
    // The party without its tab.
    chat.apply(&Message::Text { mode: 35, channel: Some(1), text: "joined".into() }, NOON);
    assert_eq!(text(&chat, &Tab::Log), "joined");
}

#[test]
fn private_messages_have_a_tab_only_when_it_was_opened() {
    let mut chat = Chat::default();
    chat.apply(&said(4, None, "one"), NOON);
    assert_eq!(last(&chat, &Tab::Local).0, Tint::LightBlue);
    chat.apply(&Message::PrivateOpened("Ana".into()), NOON);
    assert_eq!(*chat.shown(), Tab::Private("Ana".into()));
    chat.apply(&said(4, None, "two"), NOON);
    assert_eq!((text(&chat, &Tab::Private("ana".into())), text(&chat, &Tab::Local)), ("two".into(), "one".into()));
    assert!(!chat.close(&Tab::Private("ANA".into())));
    assert_eq!((chat.channels().len(), chat.shown()), (2, &Tab::Log));
}

#[test]
fn news_wait_until_the_tab_is_seen() {
    let mut chat = Chat::default();
    chat.apply(&help(), NOON);
    chat.apply(&said(7, Some(7), "x"), NOON);
    chat.apply(&said(1, None, "x"), NOON);
    let news = |chat: &Chat| chat.channels().iter().map(|channel| channel.has_news).collect::<Vec<_>>();
    assert_eq!(news(&chat), [false, false, true]);
    chat.show_next(true);
    assert_eq!((chat.shown(), news(&chat)), (&HELP, vec![false; 3]));
    chat.show_next(false);
    assert_eq!(*chat.shown(), Tab::Local);
}

#[test]
fn a_closed_channel_stays_until_it_is_taken_away() {
    let mut chat = Chat::default();
    chat.apply(&help(), NOON);
    assert!(chat.apply(&Message::ChannelClosed(7), NOON) && !chat.apply(&Message::ChannelClosed(7), NOON));
    assert_eq!(last(&chat, &HELP), (Tint::Red, Words::Closed));
    chat.apply(&help(), NOON);
    assert!(!chat.channel(&HELP).unwrap().is_closed);
    // Now the server has to know, and the two first ones never go.
    assert!(chat.close(&HELP) && !chat.close(&HELP));
    assert!(!chat.close(&Tab::Local) && !chat.close(&Tab::Log));
}

#[test]
fn nothing_grows_without_end() {
    let mut chat = Chat::default();
    for number in 0..200 {
        chat.apply(&Message::ChannelOpened { channel: number, name: String::new() }, NOON);
    }
    assert_eq!(chat.channels().len(), 50);
    for _ in 0..3_000 {
        chat.apply(&said(1, None, "x"), NOON);
    }
    let lines = &chat.channel(&Tab::Local).unwrap().lines;
    assert_eq!((lines.len(), lines.back().unwrap().number), (1_000, 3_000));
}
