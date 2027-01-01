// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a key of the client can do, besides pressing a button of the bars, and which keys do it at first.

use kinetix_core::Way;

use super::Combo;
use crate::social;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Deed {
    AttackFirst,
    AttackNext,
    AttackPrevious,
    /// The bars of a side, as `Side::ALL` counts them.
    ToggleSide(u8),
    ToggleBar(u8),
    SendLine,
    TurnChatOff,
    TurnChatOn,
    /// Only for one text.
    ChatOnce,
    CopyText,
    SelectAll,
    CloseChannel,
    NextChannel,
    PreviousChannel,
    ListChannels,
    OpenHelp,
    ShowServer,
    ShowDefault,
    ClearOldest,
    ToggleChase,
    ToggleSecure,
    SortByHand,
    CenterMap,
    /// To the right and down.
    ScrollMap(i8, i8),
    ZoomMap(i8),
    MoveFloor(i8),
    Go(Way),
    Stop,
    Leave,
    NextPreset,
    PreviousPreset,
    ToggleSound,
    ToggleFullscreen,
    ToggleNames,
    ToggleBattle,
    OpenBattle,
    ToggleParty,
    ToggleSkills,
    ToggleSpellList,
    ToggleVips,
    OpenHighscores,
    /// The official client has no key for it, only its button.
    ToggleGuild,
    /// The same for the whole Cyclopedia. Each of its pages has a key.
    ToggleCyclopedia,
    OpenItems,
    OpenBestiary,
    OpenCharms,
    OpenMap,
    OpenCharacter,
    OpenArchive,
    /// The official client has no keys for these two, only their buttons.
    OpenBosstiary,
    OpenBossSlots,
    OpenPrey,
    OpenTaskBoard,
    OpenForge,
    OpenWheel,
    OpenProficiency,
    OpenRewards,
    /// On one of its pages.
    OpenSocial(&'static str),
    ToggleKillTracker,
    ToggleBestiaryTracker,
    ToggleImbuementTracker,
    ToggleBosstiaryTracker,
    ToggleBossCooldowns,
    ToggleQuestLog,
    ToggleQuestTracker,
    ToggleUnjust,
    /// By the name of its window.
    ToggleAnalyser(&'static str),
    /// These two are not in the official client. The first one also turns off all that it does at once.
    ToggleBot,
    OpenBot,
    LootNearby,
    ManageLoot,
    OpenOptions,
    OpenHotkeys,
    OpenButtonHotkeys,
    OpenCustomHotkeys,
    // These two are not in the official client.
    ToggleInspector,
    ToggleSecondWindow,
}

/// With which way of the chat the first keys are.
#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    Always,
    Off,
    On,
}
use When::{Always, Off, On};

/// The name in the files and in the languages, and the keys that it has at first, as in the official client.
const ALL: [(Deed, &str, When, &[&str]); 111] = [
    (Deed::AttackFirst, "attack-first", Always, &[]),
    (Deed::AttackNext, "attack-next", Off, &["Space"]),
    (Deed::AttackPrevious, "attack-previous", Off, &["Ctrl+Space"]),
    (Deed::ToggleSide(0), "bottom-bars", Always, &[]),
    (Deed::ToggleSide(1), "left-bars", Always, &[]),
    (Deed::ToggleSide(2), "right-bars", Always, &[]),
    (Deed::ToggleBar(1), "bottom-bar-1", Always, &[]),
    (Deed::ToggleBar(2), "bottom-bar-2", Always, &[]),
    (Deed::ToggleBar(3), "bottom-bar-3", Always, &[]),
    (Deed::ToggleBar(4), "left-bar-1", Always, &[]),
    (Deed::ToggleBar(5), "left-bar-2", Always, &[]),
    (Deed::ToggleBar(6), "left-bar-3", Always, &[]),
    (Deed::ToggleBar(7), "right-bar-1", Always, &[]),
    (Deed::ToggleBar(8), "right-bar-2", Always, &[]),
    (Deed::ToggleBar(9), "right-bar-3", Always, &[]),
    (Deed::SendLine, "send-line", On, &["Return", "Num+Enter"]),
    (Deed::TurnChatOff, "chat-off", Always, &[]),
    (Deed::TurnChatOn, "chat-on", Always, &[]),
    (Deed::ChatOnce, "chat-once", Off, &["Return", "Num+Enter"]),
    (Deed::CopyText, "copy-text", Always, &["Ctrl+C"]),
    (Deed::SelectAll, "select-all", On, &["Ctrl+A"]),
    (Deed::CloseChannel, "close-channel", Always, &["Ctrl+E"]),
    (Deed::NextChannel, "next-channel", Always, &["Tab"]),
    (Deed::PreviousChannel, "previous-channel", Always, &["Shift+Tab"]),
    (Deed::ListChannels, "list-channels", Always, &["Ctrl+O"]),
    (Deed::OpenHelp, "help-channel", Always, &["Ctrl+T"]),
    (Deed::ShowServer, "server-channel", Always, &[]),
    (Deed::ShowDefault, "default-channel", Always, &["Alt+D"]),
    (Deed::ClearOldest, "clear-oldest", Always, &["Alt+W"]),
    (Deed::ToggleChase, "chase", Always, &[]),
    (Deed::ToggleSecure, "secure", Always, &[]),
    (Deed::SortByHand, "sort-by-hand", Off, &["Shift+S"]),
    (Deed::CenterMap, "center-map", Always, &[]),
    (Deed::ScrollMap(0, -1), "scroll-north", Always, &["Alt+Up"]),
    (Deed::ScrollMap(1, 0), "scroll-east", Always, &["Alt+Right"]),
    (Deed::ScrollMap(0, 1), "scroll-south", Always, &["Alt+Down"]),
    (Deed::ScrollMap(-1, 0), "scroll-west", Always, &["Alt+Left"]),
    (Deed::ZoomMap(1), "zoom-in", Always, &["Alt+End"]),
    (Deed::ZoomMap(-1), "zoom-out", Always, &["Alt+Home"]),
    (Deed::MoveFloor(-1), "floor-up", Always, &["Alt+PgUp"]),
    (Deed::MoveFloor(1), "floor-down", Always, &["Alt+PgDown"]),
    (Deed::Go(Way::North), "go-north", Off, &["W"]),
    (Deed::Go(Way::NorthEast), "go-north-east", Off, &["E"]),
    (Deed::Go(Way::East), "go-east", Off, &["D"]),
    (Deed::Go(Way::SouthEast), "go-south-east", Off, &["C"]),
    (Deed::Go(Way::South), "go-south", Off, &["S"]),
    (Deed::Go(Way::SouthWest), "go-south-west", Off, &["Z"]),
    (Deed::Go(Way::West), "go-west", Off, &["A"]),
    (Deed::Go(Way::NorthWest), "go-north-west", Off, &["Q"]),
    (Deed::Stop, "stop", Always, &["Esc"]),
    (Deed::Leave, "leave", Always, &["Ctrl+L", "Ctrl+Q"]),
    (Deed::NextPreset, "next-preset", Always, &["Ctrl+J"]),
    (Deed::PreviousPreset, "previous-preset", Always, &[]),
    (Deed::ToggleSound, "sound", Always, &[]),
    (Deed::ToggleFullscreen, "fullscreen", Always, &["Ctrl+F", "Alt+Return"]),
    (Deed::ToggleNames, "names", Always, &["Ctrl+N"]),
    (Deed::ToggleBattle, "battle", Always, &["Ctrl+B"]),
    (Deed::OpenBattle, "second-battle", Always, &[]),
    (Deed::ToggleParty, "party-list", Always, &[]),
    (Deed::ToggleSkills, "skills", Always, &["Alt+S"]),
    (Deed::ToggleSpellList, "spell-list", Always, &["Alt+L"]),
    (Deed::ToggleVips, "vip-list", Always, &["Ctrl+P"]),
    (Deed::ToggleGuild, "guild", Always, &[]),
    (Deed::ToggleCyclopedia, "cyclopedia", Always, &[]),
    (Deed::OpenHighscores, "highscores", Always, &[]),
    (Deed::OpenItems, "items", Always, &[]),
    (Deed::OpenBestiary, "bestiary", Always, &[]),
    (Deed::OpenCharms, "charms", Always, &[]),
    (Deed::OpenMap, "cyclopedia-map", Always, &[]),
    (Deed::OpenCharacter, "cyclopedia-character", Always, &[]),
    (Deed::OpenArchive, "magical-archive", Always, &[]),
    (Deed::OpenBosstiary, "bosstiary", Always, &[]),
    (Deed::OpenBossSlots, "boss-slots", Always, &[]),
    (Deed::OpenPrey, "prey", Always, &[]),
    (Deed::OpenTaskBoard, "task-board", Always, &[]),
    (Deed::OpenForge, "forge", Always, &[]),
    (Deed::OpenWheel, "wheel", Always, &[]),
    (Deed::OpenProficiency, "proficiency", Always, &[]),
    (Deed::OpenRewards, "reward-wall", Always, &[]),
    (Deed::OpenSocial(social::FRIENDS), "social", Always, &[]),
    (Deed::OpenSocial(social::INVITATIONS), "social-invitations", Always, &[]),
    (Deed::OpenSocial(social::SEARCH), "social-search", Always, &[]),
    (Deed::OpenSocial(social::BADGES), "social-badges", Always, &[]),
    (Deed::OpenSocial(social::RULES), "social-rules", Always, &[]),
    (Deed::ToggleKillTracker, "kill-tracker", Always, &[]),
    (Deed::ToggleBosstiaryTracker, "bosstiary-tracker", Always, &[]),
    (Deed::ToggleBossCooldowns, "boss-cooldowns", Always, &[]),
    (Deed::ToggleBestiaryTracker, "bestiary-tracker", Always, &[]),
    (Deed::ToggleImbuementTracker, "imbuement-tracker", Always, &[]),
    (Deed::ToggleQuestLog, "quest-log", Always, &["Ctrl+U"]),
    (Deed::ToggleQuestTracker, "quest-tracker", Always, &[]),
    (Deed::ToggleUnjust, "unjust-points", Always, &[]),
    (Deed::ToggleAnalyser("analytics-selector"), "analytics-selector", Always, &[]),
    (Deed::ToggleAnalyser("hunt-analyser"), "hunt-analyser", Always, &[]),
    (Deed::ToggleAnalyser("loot-analyser"), "loot-analyser", Always, &[]),
    (Deed::ToggleAnalyser("supply-analyser"), "supply-analyser", Always, &[]),
    (Deed::ToggleAnalyser("impact-analyser"), "impact-analyser", Always, &[]),
    (Deed::ToggleAnalyser("input-analyser"), "input-analyser", Always, &[]),
    (Deed::ToggleAnalyser("xp-analyser"), "xp-analyser", Always, &[]),
    (Deed::ToggleAnalyser("drop-tracker"), "drop-tracker", Always, &[]),
    (Deed::ToggleAnalyser("party-hunt"), "party-hunt", Always, &[]),
    (Deed::ToggleBot, "bot-on", Always, &["Pause"]),
    (Deed::OpenBot, "bot", Always, &["Ctrl+Shift+B"]),
    (Deed::LootNearby, "loot-nearby", Always, &["Alt+Q"]),
    (Deed::ManageLoot, "manage-containers", Always, &[]),
    (Deed::OpenOptions, "options", Always, &["Ctrl+Shift+O"]),
    (Deed::OpenHotkeys, "options-hotkeys", Always, &[]),
    (Deed::OpenButtonHotkeys, "options-button-hotkeys", Always, &[]),
    (Deed::OpenCustomHotkeys, "options-custom-hotkeys", Always, &["Ctrl+K"]),
    (Deed::ToggleInspector, "inspector", Always, &["Ctrl+Shift+I"]),
    (Deed::ToggleSecondWindow, "second-window", Always, &["Ctrl+Shift+M"]),
];

impl Deed {
    pub fn all() -> impl Iterator<Item = Self> {
        ALL.iter().map(|(deed, ..)| *deed)
    }

    pub fn name(self) -> &'static str {
        ALL.iter().find(|(known, ..)| *known == self).map_or("", |(_, name, ..)| name)
    }

    pub fn named(name: &str) -> Option<Self> {
        ALL.iter().find(|(_, known, ..)| *known == name).map(|(deed, ..)| *deed)
    }

    /// Each one with the keys that it has at first.
    pub fn with_keys(is_chat_on: bool) -> impl Iterator<Item = (Self, Vec<Combo>)> {
        let not_now = if is_chat_on { Off } else { On };
        ALL.iter().filter(move |(.., when, _)| *when != not_now).map(|(deed, .., keys)| {
            let keys = keys.iter().filter_map(|key| Combo::read(key));
            (*deed, keys.collect())
        })
    }

    /// Walking stops when its key goes up, whatever else is held.
    pub fn needs_single(self) -> bool {
        matches!(self, Self::Go(_))
    }

    /// Goes on while its key is held.
    pub fn repeats(self) -> bool {
        matches!(self, Self::ScrollMap(..) | Self::ZoomMap(_) | Self::MoveFloor(_))
    }

    /// Also makes sense without a character in the game.
    pub fn is_anywhere(self) -> bool {
        matches!(
            self,
            Self::ToggleSound
                | Self::ToggleFullscreen
                | Self::OpenOptions
                | Self::ToggleInspector
                | Self::ToggleSecondWindow
        )
    }
}
