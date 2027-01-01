// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The options as the rest of the client reads them, without looking for each one in the data.

use std::time::Duration;

use kinetix_audio::Settings;
use kinetix_render::Smoothing;
use kinetix_ui::Value;

use super::sound;

/// Which keys and how they walk, turn and carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keys {
    /// Milliseconds that a key is down before it does the same again.
    pub delay: u32,
    /// Ctrl, Shift and Alt: held with a key that walks, the character only turns.
    pub turns_with: [bool; 3],
    pub turns_when_blocked: bool,
    /// Without Ctrl, the player is asked how many of a pile.
    pub ctrl_drags_all: bool,
    pub stops_chase: bool,
    pub lets_everyone_inspect: bool,
}

/// What is over a creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lines {
    pub name: bool,
    pub health: bool,
    pub mana: bool,
    pub harmony: bool,
    pub marks: bool,
}

/// What is over all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks {
    pub own: Lines,
    pub others: Lines,
    pub npc_icons: bool,
}

/// What the chat keeps, and how its lines are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Log {
    pub info: bool,
    pub events: bool,
    pub status: bool,
    pub status_of_others: bool,
    pub private_tabs: bool,
    /// Who comes to a channel and who goes.
    pub visits: bool,
    pub times: bool,
    pub seconds: bool,
    pub levels: bool,
}

/// What is written over the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverMap {
    pub messages: bool,
    pub private: bool,
    pub potions: bool,
    pub spells: bool,
    pub spells_of_others: bool,
    pub item_use: bool,
    pub loot: bool,
    pub boosted: bool,
    pub offline_training: bool,
    pub store: bool,
    pub combat_frames: bool,
    pub pvp_frames: bool,
}

/// How much is seen of the effects of each one, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub own: f32,
    pub others: f32,
    pub creatures: f32,
    /// The creatures in the room of a boss.
    pub bosses: f32,
    /// The numbers of who loses or gains something.
    pub amounts: bool,
}

/// How who is attacked or followed is marked on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetLook {
    pub frame: bool,
    pub color: bool,
}

/// What is over a button of the bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Buttons {
    pub key: bool,
    pub amount: bool,
    pub parameter: bool,
    pub wait: bool,
    pub seconds: bool,
    pub hint: bool,
    /// What the character learns goes to them by itself.
    pub inserts: bool,
}

/// Where the time and the charges that an item has left are seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expiry {
    pub inventory: bool,
    pub containers: bool,
    pub unused: bool,
}

/// Each part goes from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    pub is_shown: bool,
    /// Light even where there is none.
    pub ambient: f32,
    /// How much of the light goes from one floor to the other.
    pub floors: f32,
    /// How much is left under a cloud.
    pub clouds: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Choices {
    pub keys: Keys,
    pub marks: Marks,
    pub log: Log,
    pub over_map: OverMap,
    pub buttons: Buttons,
    pub expiry: Expiry,
    pub light: Light,
    pub seen: Seen,
    pub smoothing: Smoothing,
    /// The map is only seen in sizes that keep its pixels equal.
    pub whole_sizes: bool,
    pub fullscreen: bool,
    pub vsync: bool,
    /// Pictures in a second.
    pub frames: u32,
    pub status_bar: bool,
    pub waiting_bar: bool,
    pub native_pointer: bool,
    pub loot_color: LootColor,
    pub target: TargetLook,
    /// The tile and what is on it, under the pointer.
    pub marks_pointed: bool,
    /// Corpses with something in them shine.
    pub shows_loot: bool,
    pub sound: Settings,
    /// Where the sounds go. Empty for the one of the system.
    pub sound_device: String,
}

/// What is used without anything else, as when a file of it is bad.
const DELAY: u32 = 250;
const FRAMES: u32 = 60;

/// How it is seen what things are worth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LootColor {
    #[default]
    None,
    Corners,
    Frames,
}

impl Choices {
    pub fn read(options: &Value) -> Self {
        let find = |path: &str| path.split('.').try_fold(options, |value, name| value.get(name));
        let is = |path: &str| find(path).is_some_and(Value::is_true);
        let number = |path: &str, otherwise: u32| {
            find(path).and_then(Value::number).map_or(otherwise, |number| number.round().clamp(0.0, 1000.0) as u32)
        };
        let part = |path: &str| number(path, 0).min(100) as f32 / 100.0;
        let over = |who: &str, has_bars: bool| {
            let is = |what: &str| is(&format!("{who}.shown")) && is(&format!("{who}.{what}"));
            Lines {
                name: is("name"),
                health: has_bars && is("health"),
                mana: has_bars && is("mana"),
                harmony: has_bars && is("harmony"),
                marks: is("marks"),
            }
        };
        let messages = is("over-map.messages");
        let over_map = |name: &str| messages && is(&format!("over-map.{name}"));
        Self {
            keys: Keys {
                delay: if is("keyboard.default-delay") { DELAY } else { number("keyboard.delay", DELAY) },
                turns_with: [is("keyboard.turn-ctrl"), is("keyboard.turn-shift"), is("keyboard.turn-alt")],
                turns_when_blocked: is("keyboard.turn-when-blocked"),
                ctrl_drags_all: is("keyboard.ctrl-drags-all"),
                stops_chase: is("chase-off"),
                lets_everyone_inspect: is("allow-inspect"),
            },
            marks: Marks {
                own: over("own", is("show-bars")),
                others: over("others", true),
                npc_icons: is("others.shown") && is("others.npc-icons"),
            },
            log: Log {
                info: is("log.info"),
                events: is("log.events"),
                status: is("log.status"),
                status_of_others: is("log.status-of-others"),
                private_tabs: is("log.private-tabs"),
                visits: is("log.visits"),
                times: is("log.times"),
                seconds: is("log.seconds"),
                levels: is("log.levels"),
            },
            over_map: OverMap {
                messages,
                private: over_map("private"),
                potions: over_map("potions"),
                spells: over_map("spells"),
                spells_of_others: over_map("spells-of-others"),
                item_use: over_map("item-use"),
                loot: over_map("loot"),
                boosted: over_map("boosted"),
                offline_training: over_map("offline-training"),
                store: over_map("store"),
                combat_frames: is("over-map.combat-frames"),
                pvp_frames: is("over-map.pvp-frames"),
            },
            buttons: Buttons {
                key: is("buttons.key"),
                amount: is("buttons.amount"),
                parameter: is("buttons.parameter"),
                wait: is("buttons.wait"),
                seconds: is("buttons.seconds"),
                hint: is("buttons.hint"),
                inserts: is("buttons.inserts"),
            },
            expiry: Expiry {
                inventory: is("expiry.inventory"),
                containers: is("expiry.containers"),
                unused: is("expiry.unused"),
            },
            light: Light {
                is_shown: is("light.shown"),
                ambient: part("light.ambient"),
                floors: part("light.floors"),
                clouds: part("light.clouds"),
            },
            seen: Seen {
                own: part("effects.own"),
                others: part("effects.others"),
                creatures: part("effects.creatures"),
                bosses: part("effects.bosses"),
                amounts: is("over-map.amounts"),
            },
            smoothing: match find("antialiasing") {
                Some(Value::Text(name)) if name == "none" => Smoothing::None,
                Some(Value::Text(name)) if name == "smooth" => Smoothing::Smooth,
                _ => Smoothing::Retro,
            },
            whole_sizes: is("whole-sizes"),
            fullscreen: is("fullscreen"),
            vsync: is("vsync"),
            frames: number("frames", FRAMES).max(1),
            status_bar: is("status-bar"),
            waiting_bar: is("waiting-bar"),
            native_pointer: is("native-pointer"),
            loot_color: match find("loot-color") {
                Some(Value::Text(name)) if name == "corners" => LootColor::Corners,
                Some(Value::Text(name)) if name == "frames" => LootColor::Frames,
                _ => LootColor::None,
            },
            target: match find("target-look") {
                Some(Value::Text(name)) if name == "none" => TargetLook { frame: false, color: false },
                Some(Value::Text(name)) if name == "frame" => TargetLook { frame: true, color: false },
                Some(Value::Text(name)) if name == "color" => TargetLook { frame: false, color: true },
                _ => TargetLook { frame: true, color: true },
            },
            marks_pointed: is("mark-pointed"),
            shows_loot: is("loot-shine"),
            sound: sound::read(options.get("sound")),
            sound_device: find("sound.device").map(ToString::to_string).unwrap_or_default(),
        }
    }
}

impl Choices {
    /// Between two pictures of the map.
    pub fn frame(&self) -> Duration {
        Duration::from_micros(u64::from(1_000_000_u32.div_ceil(self.frames.max(1))))
    }
}

/// How they begin.
impl Default for Choices {
    fn default() -> Self {
        Self::read(&super::Rules::read().options)
    }
}

impl Default for Marks {
    fn default() -> Self {
        Choices::default().marks
    }
}

impl Default for Log {
    fn default() -> Self {
        Choices::default().log
    }
}

impl Default for OverMap {
    fn default() -> Self {
        Choices::default().over_map
    }
}

impl Default for Seen {
    fn default() -> Self {
        Choices::default().seen
    }
}

impl Default for Buttons {
    fn default() -> Self {
        Choices::default().buttons
    }
}
