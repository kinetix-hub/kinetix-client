// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which lines of the chat are heard.

use kinetix_audio::{Chat, Heard};
use kinetix_protocol::Speech;
use kinetix_state::Tab;

use crate::talk::Talk;

/// Of the bank of sounds: a line in a tab, and one that is only for the player and has no tab.
const LINE: u32 = 2782;
const WHISPER: u32 = 2783;
/// Of what is said.
const PRIVATE: u8 = 4;
const NPC: u8 = 10;

/// What a line sounds like. What others say around the character is not heard, nor what the player wrote.
/// ASSUMED(15.40): the player's own lines were not found among the ones that the official client plays.
pub fn heard(speech: &Speech, talk: &Talk) -> Option<Heard> {
    if speech.who.eq_ignore_ascii_case(talk.own()) {
        return None;
    }
    let (sound, chat) = match (speech.mode, speech.channel) {
        (PRIVATE, _) if talk.has(&Tab::Private(speech.who.clone())) => (LINE, Chat::Private),
        (PRIVATE, _) => (WHISPER, Chat::Local),
        (NPC, _) => (LINE, Chat::Npc),
        (_, Some(channel)) if talk.has(&Tab::Channel(channel)) => (LINE, group_of(channel)),
        _ => return None,
    };
    Some(Heard { chat: Some(chat), ..Heard::here(sound) })
}

/// The numbers of the channels say what they are, as in the official client.
pub fn group_of(channel: u16) -> Chat {
    match channel {
        0 => Chat::Guild,
        1 => Chat::Party,
        2..10 => Chat::Global,
        10..10_000 => Chat::Private,
        10_000..20_000 => Chat::Guild,
        20_000..30_000 => Chat::TeamFinder,
        _ => Chat::Party,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_of_a_channel_says_what_it_is() {
        let groups = [0, 1, 7, 10, 10_000, 20_000, 30_000, u16::MAX].map(group_of);
        assert_eq!(
            groups,
            [
                Chat::Guild,
                Chat::Party,
                Chat::Global,
                Chat::Private,
                Chat::Guild,
                Chat::TeamFinder,
                Chat::Party,
                Chat::Party
            ]
        );
    }
}
