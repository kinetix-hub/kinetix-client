// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player chose to hear.

use kinetix_audio::{Battle, ChatSounds, CreatureSounds, Settings};
use kinetix_ui::Value;

pub fn read(sound: Option<&Value>) -> Settings {
    let find = |path: &str| path.split('.').try_fold(sound?, |value, name| value.get(name));
    let is = |path: &str| find(path).is_some_and(Value::is_true);
    let volume = |path: &str| {
        find(path).and_then(Value::number).map_or(0.0, |percent| (percent.round().clamp(0.0, 100.0) / 100.0) as f32)
    };
    let battle = |who: &str| Battle {
        volume: volume(&format!("{who}.volume")),
        spells: is(&format!("{who}.spells")),
        attack: is(&format!("{who}.attack")),
        healing: is(&format!("{who}.healing")),
        support: is(&format!("{who}.support")),
        weapons: is(&format!("{who}.weapons")),
    };
    // Announcements are among the messages of the chat, and go with them.
    let is_chat_heard = is("chat.shown");
    Settings {
        master: volume("master"),
        own: battle("own"),
        others: battle("others"),
        creatures: CreatureSounds {
            volume: volume("creatures.volume"),
            noises: is("creatures.noises"),
            deaths: is("creatures.deaths"),
            attacks: is("creatures.attacks"),
        },
        ambience: volume("ambience"),
        items: volume("items"),
        food: is("food"),
        moved_items: is("moved-items"),
        events: volume("events"),
        music: volume("music"),
        anthem: is("anthem"),
        interface: volume("interface"),
        interactions: is("interactions"),
        party: is("party"),
        vip: is("vip"),
        raids: is_chat_heard && is("chat.raids"),
        game_messages: is_chat_heard && is("chat.system"),
        chat: ChatSounds {
            shown: is_chat_heard,
            party: is("chat.party"),
            guild: is("chat.guild"),
            local: is("chat.local"),
            private: is("chat.private"),
            npcs: is("chat.npcs"),
            global: is("chat.global"),
            team_finder: is("chat.team-finder"),
        },
    }
}
