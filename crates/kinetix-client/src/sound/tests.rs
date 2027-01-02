// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is heard, without a device and without the files of the sounds.

use std::time::Instant;

use kinetix_audio::Chat;
use kinetix_protocol::Speech;

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn stage() -> Stage {
    let given = ["--root", PROJECT].map(str::to_owned);
    Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap()
}

#[test]
fn the_key_turns_everything_off_and_back_to_how_it_was() {
    let (mut stage, mut sound) = (stage(), Sound::default());
    stage.change(MASTER, Value::Number(40.0));
    let mut press = |stage: &mut Stage| {
        sound.toggle(stage);
        stage.number(MASTER)
    };
    assert_eq!([press(&mut stage), press(&mut stage)], [Some(0.0), Some(40.0)]);
    // It was already off when the client began.
    stage.change(MASTER, Value::Number(0.0));
    assert_eq!([press(&mut stage), press(&mut stage)], [Some(100.0), Some(0.0)]);
}

#[test]
fn without_files_the_page_knows_that_there_is_nothing() {
    let (mut stage, mut sound) = (stage(), Sound::open(Path::new("nowhere"), false, || {}));
    stage.change("sound.ready", true.into());
    sound.update(&mut stage);
    assert!(!stage.is_true("sound.ready"));
    // What was asked for is not kept for later.
    stage.update();
    sound.update(&mut stage);
    assert!(stage.interface.take_sounds().is_empty());
}

#[test]
fn only_what_others_write_is_heard_and_each_one_in_its_group() {
    let mut stage = stage();
    let mut talk = Talk::new(&mut stage);
    let says = |mode, who: &str, channel| Speech {
        number: 0,
        who: who.into(),
        level: 1,
        mode,
        at: None,
        channel,
        text: "hello".into(),
    };
    let group = |speech: &Speech, talk: &Talk| chat::heard(speech, talk).and_then(|heard| heard.chat);
    let whisper = says(4, "Someone", None);
    assert_eq!(group(&whisper, &talk), Some(Chat::Local));
    talk.hear(&Message::PrivateOpened("someone".into()), Instant::now(), &stage.interface);
    assert_eq!(group(&whisper, &talk), Some(Chat::Private));
    // What is said around the character, and in a channel that is not open.
    assert_eq!([group(&says(1, "Someone", None), &talk), group(&says(7, "Someone", Some(3)), &talk)], [None, None]);
    let opened = Message::ChannelOpened { channel: 3, name: "World Chat".into() };
    talk.hear(&opened, Instant::now(), &stage.interface);
    assert_eq!(group(&says(7, "Someone", Some(3)), &talk), Some(Chat::Global));
    assert_eq!(group(&says(10, "Sam", None), &talk), Some(Chat::Npc));
    // The own name is not known yet, and a line without a name is of nobody.
    assert_eq!(group(&says(7, "", Some(3)), &talk), None);
}
