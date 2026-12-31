// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::settings::Battle;
use crate::speaker::{Play, Voice};

const MINUTE: u64 = 60_000;
/// Three pieces of music: a common one, one that comes at once and the one of the login.
const COMMON: u32 = 1;
const AT_ONCE: u32 = 2;
const TITLE: u32 = 3;

/// A group of fields: which one it is, its size and what is in it.
fn group(number: u8, parts: &[&[u8]]) -> Vec<u8> {
    let inside = parts.concat();
    [&[number << 3 | 2, u8::try_from(inside.len()).unwrap()], &inside[..]].concat()
}

fn effect(id: u8, kind: u8, file: u8) -> Vec<u8> {
    group(2, &[&[8, id, 0x10, kind], &group(5, &[&[8, file]])])
}

fn sounds() -> Arc<Sounds> {
    let bytes = [
        // 1: a weapon, 2: the interface, 3: an ambience.
        effect(1, 4, 11),
        effect(2, 12, 12),
        effect(3, 8, 13),
        group(3, &[&[8, 25, 0x10, 21], &group(3, &[&[8, 3, 0x10, 60]]), &group(3, &[&[8, 3, 0x10, 20]])]),
        group(3, &[&[8, 28, 0x10, 22]]),
        // One from the first item on, and another from the fifth.
        group(4, &[&[0x10, 9], &group(3, &[&[8, 5, 0x10, 32]]), &group(3, &[&[8, 1, 0x10, 31]])]),
        group(5, &[&[8, 1, 0x10, 41, 0x18, 1]]),
        group(5, &[&[8, 2, 0x10, 42, 0x18, 2]]),
        group(5, &[&[8, 3, 0x10, 43, 0x18, 3]]),
    ];
    Arc::new(Sounds::read(&bytes.concat()).unwrap())
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Did {
    Play(u32, f32),
    Loudness(u32, f32),
    Stop(u32, u32),
}
use Did::{Loudness, Stop};

/// Writes what it is asked for. A voice has the number of its file.
#[derive(Default)]
struct Fake {
    did: Vec<Did>,
    playing: Vec<Voice>,
    volumes: Vec<(Group, f32)>,
}

impl Fake {
    fn take(&mut self) -> Vec<Did> {
        std::mem::take(&mut self.did)
    }
}

impl Speaker for Fake {
    fn play(&mut self, play: Play) -> Option<Voice> {
        self.did.push(Did::Play(play.file, (play.loudness * 100.0).round() / 100.0));
        self.playing.push(play.file.into());
        Some(play.file.into())
    }

    fn set_loudness(&mut self, voice: Voice, loudness: f32, _: u32) {
        self.did.push(Loudness(voice as u32, (loudness * 100.0).round() / 100.0));
    }

    fn stop(&mut self, voice: Voice, fade: u32) {
        self.did.push(Stop(voice as u32, fade));
        self.playing.retain(|playing| *playing != voice);
    }

    fn is_playing(&self, voice: Voice) -> bool {
        self.playing.contains(&voice)
    }

    fn set_volume(&mut self, group: Group, volume: f32) {
        self.volumes.push((group, volume));
    }
}

fn all() -> Settings {
    let battle = Battle { volume: 1.0, weapons: true, ..Battle::default() };
    Settings {
        master: 1.0,
        own: battle,
        others: battle,
        ambience: 1.0,
        music: 0.5,
        anthem: true,
        interface: 1.0,
        interactions: true,
        ..Settings::default()
    }
}

fn player() -> (Player, Fake) {
    let mut player = Player::new(sounds(), Chance::with(7));
    player.receive(Inbox { settings: Some(all()), ..Inbox::default() });
    (player, Fake::default())
}

fn hit(steps: u32) -> Heard {
    Heard { source: SoundSource::OtherPlayer, steps, ..Heard::here(1) }
}

/// Goes on until the moment, as the thread does.
fn until(player: &mut Player, fake: &mut Fake, from: u64, to: u64) -> Vec<(u64, Did)> {
    let mut did = Vec::new();
    let mut now = from;
    while now <= to {
        let due = player.update(now, fake);
        did.extend(fake.take().into_iter().map(|one| (now, one)));
        let Some(due) = due else { break };
        assert!(due > now, "it would never rest");
        now = due;
    }
    did
}

#[test]
fn the_same_sound_from_many_places_is_only_the_nearest() {
    let (mut player, mut fake) = player();
    let mut inbox = Inbox::default();
    [hit(7), hit(3), hit(5), Heard::here(2)].into_iter().for_each(|heard| inbox.hear(heard));
    player.receive(inbox);
    player.update(0, &mut fake);
    assert_eq!(fake.take(), [Did::Play(11, 0.7), Did::Play(12, 1.0)]);
    assert!(fake.volumes.contains(&(Group::Music, 0.5)));
    // From ten steps it is not heard, and one that nobody knows is nothing.
    player.receive(Inbox { heard: vec![hit(10), Heard::here(99)], ..Inbox::default() });
    player.update(1, &mut fake);
    assert_eq!(fake.take(), []);
}

#[test]
fn there_is_a_most_of_what_waits() {
    let mut inbox = Inbox::default();
    (0..1000).for_each(|sound| inbox.hear(Heard::here(sound)));
    assert_eq!(inbox.heard.len(), MOST_VOICES);
}

#[test]
fn what_comes_after_the_others_waits_a_moment() {
    let (mut player, mut fake) = player();
    player.receive(Inbox { heard: vec![Heard { is_late: true, ..hit(0) }], ..Inbox::default() });
    assert_eq!(player.update(10, &mut fake), Some(10 + LATE));
    assert_eq!(fake.take(), []);
    player.update(10 + LATE, &mut fake);
    assert_eq!(fake.take(), [Did::Play(11, 1.0)]);
}

#[test]
fn a_place_has_one_sound_that_goes_on_and_others_now_and_then() {
    let (mut player, mut fake) = player();
    player.receive(Inbox { ambience: Some(25), ..Inbox::default() });
    let did = until(&mut player, &mut fake, 1000, 5 * MINUTE);
    assert_eq!(did[0], (1000, Did::Play(21, 1.0)));
    assert_eq!(did[1], (1000, Did::Play(13, 1.0)), "the first one comes at once");
    // One each minute and three each minute, half more or less.
    assert!((14..=42).contains(&did.len()), "{}", did.len());
    player.receive(Inbox { ambience: Some(28), ..Inbox::default() });
    player.update(6 * MINUTE, &mut fake);
    assert_eq!(fake.take(), [Stop(21, 1000), Did::Play(22, 1.0)]);
    // One that is not known is silence.
    player.receive(Inbox { ambience: Some(99), ..Inbox::default() });
    assert_eq!(player.update(7 * MINUTE, &mut fake), None);
    assert_eq!(fake.take(), [Stop(22, 1000)]);
}

#[test]
fn things_are_heard_by_how_many_and_how_near_they_are() {
    let (mut player, mut fake) = player();
    let mut around = |count, steps| {
        player.receive(Inbox { nearby: Some(vec![Nearby { thing: 0, count, steps }]), ..Inbox::default() });
        player.update(0, &mut fake);
        fake.take()
    };
    assert_eq!(around(4, 2), [Did::Play(31, 0.8)]);
    assert_eq!(around(3, 2), []);
    assert_eq!(around(4, 5), [Loudness(31, 0.5)]);
    assert_eq!(around(5, 5), [Stop(31, 500), Did::Play(32, 0.5)]);
    player.receive(Inbox { nearby: Some(Vec::new()), ..Inbox::default() });
    player.update(0, &mut fake);
    assert_eq!(fake.take(), [Stop(32, 500)]);
}

#[test]
fn the_music_of_the_login_gives_way_and_the_next_one_waits() {
    let (mut player, mut fake) = player();
    player.receive(Inbox { music: Some(TITLE), ..Inbox::default() });
    player.update(0, &mut fake);
    assert_eq!(fake.take(), [Did::Play(43, 1.0)]);
    player.receive(Inbox { music: Some(COMMON), ..Inbox::default() });
    let did = until(&mut player, &mut fake, 1000, 3 * MINUTE);
    assert_eq!(did[0], (1000, Stop(43, 2000)));
    let (at, played) = did[1];
    assert!(played == Did::Play(41, 1.0) && (11_000..=121_000).contains(&at), "{at}");
    // One that comes at once takes its place.
    player.receive(Inbox { music: Some(AT_ONCE), ..Inbox::default() });
    player.update(4 * MINUTE, &mut fake);
    assert_eq!(fake.take(), [Stop(41, 2000), Did::Play(42, 1.0)]);
}

#[test]
fn a_common_music_ends_and_comes_again_much_later() {
    let (mut player, mut fake) = player();
    player.receive(Inbox { music: Some(COMMON), ..Inbox::default() });
    player.update(0, &mut fake);
    assert_eq!(fake.take(), [Did::Play(41, 1.0)]);
    // Without another, it is left to end.
    player.receive(Inbox { music: Some(0), ..Inbox::default() });
    player.update(1000, &mut fake);
    assert_eq!(fake.take(), []);
    player.receive(Inbox { music: Some(COMMON), ..Inbox::default() });
    player.update(2000, &mut fake);
    fake.playing.clear();
    let did = until(&mut player, &mut fake, 3000, 25 * MINUTE);
    let (at, played) = did[0];
    assert!(played == Did::Play(41, 1.0) && (603_000..=1_203_000).contains(&at), "{at}");
}

#[test]
fn what_is_turned_off_stops_and_comes_back() {
    let (mut player, mut fake) = player();
    let around = vec![Nearby { thing: 0, count: 1, steps: 0 }];
    let music = Some(TITLE);
    player.receive(Inbox { ambience: Some(28), nearby: Some(around), music, ..Inbox::default() });
    player.update(0, &mut fake);
    assert_eq!(fake.take().len(), 3);
    let off = Settings { ambience: 0.0, anthem: false, ..all() };
    player.receive(Inbox { settings: Some(off), ..Inbox::default() });
    player.update(1, &mut fake);
    assert_eq!(fake.take(), [Stop(22, 0), Stop(31, 0), Stop(43, 0)]);
    player.receive(Inbox { settings: Some(all()), ..Inbox::default() });
    player.update(2, &mut fake);
    assert_eq!(fake.take().len(), 3);
    // Another device has to be told everything again.
    player.forget();
    let mut other = Fake::default();
    player.update(3, &mut other);
    assert_eq!((other.did.len(), other.volumes.len()), (3, Group::ALL.len()));
}
