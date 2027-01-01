// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What each key does when no window takes it. Which key it is, the player chooses in the options.

use std::time::Instant;

use kinetix_core::Way;
use kinetix_protocol::Order;
use kinetix_script::GameCommand;
use kinetix_ui::{Key, Keyboard};
use winit::event::{ElementState, KeyEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};

use super::mouse::held;
use super::{App, Shown};
use crate::action_bars::Heard;
use crate::battle::Other;
use crate::bot::{self, Runner};
use crate::cyclopedia::Cyclopedia;
use crate::forge;
use crate::hands::Held;
use crate::highscores;
use crate::hotkeys::{Combo, Deed, Does, Hotkeys};
use crate::keys;
use crate::prey::{self, Preys};
use crate::proficiency;
use crate::pvp;
use crate::session::Session;
use crate::social;
use crate::soulseals::Soulseals;
use crate::talk::Channel;
use crate::tasks::{self, Tasks};
use crate::typing::edit;
use crate::vips;
use crate::wheel;

const MODE: &str = "chat-input.mode";

impl App {
    /// The keys that always walk, or turn with another one held.
    pub(super) fn key(&mut self, key: PhysicalKey, state: ElementState) {
        let PhysicalKey::Code(code) = key else { return };
        let Some(way) = keys::way(code) else { return };
        match state {
            ElementState::Released => self.with_session(|session| session.release(way)),
            ElementState::Pressed if self.turns() && !way.is_diagonal() => self.turn(way),
            ElementState::Pressed if self.modifiers.is_empty() => self.walk(way),
            ElementState::Pressed => {}
        }
    }

    /// Whether one of the keys with which the player chose to turn is held.
    fn turns(&self) -> bool {
        let is_held = [self.modifiers.control_key(), self.modifiers.shift_key(), self.modifiers.alt_key()];
        is_held.into_iter().zip(self.stage.choices.keys.turns_with).any(|(is_held, turns)| is_held && turns)
    }

    fn turn(&mut self, way: Way) {
        self.with_session(|session| session.turn(way.facing()));
    }

    fn walk(&mut self, way: Way) {
        self.minimap.give_up();
        self.walk_by_hand();
        self.with_session(|session| session.press(way));
    }

    /// Who attacks and walks by hand may stop going after the other.
    pub(super) fn walk_by_hand(&mut self) {
        if self.stage.choices.keys.stops_chase {
            self.with_session(Session::stop_chase);
        }
    }

    /// Whether the key was for the hands, for a button of the bars or for something that the client does. It is asked
    /// before anything is written, because the player can choose any key, also while the chat is on.
    pub(super) fn grips_key(&mut self, events: &ActiveEventLoop, event: &KeyEvent) -> bool {
        let PhysicalKey::Code(code) = event.physical_key else { return false };
        if event.state == ElementState::Released {
            self.action_bars.key_released(code);
            if let Some(way) = self.walking.remove(&code) {
                self.with_session(|session| session.release(way));
            }
            return false;
        }
        if self.hands.key(code, &mut self.stage) {
            return true;
        }
        let keys = held(self.modifiers);
        if !self.action_bars.is_ready() {
            return self.does_outside(events, code, keys, event.repeat);
        }
        let is_free = self.stage.interface.keyboard() != Keyboard::Interface && !self.stage.interface.has_popup();
        let in_lists = |stage: &mut _| {
            let is_near = Cyclopedia::key(code, stage) || Preys::key(code, stage);
            is_near || Tasks::key(code, stage) || Soulseals::key(code, stage)
        };
        if is_free && (self.minimap.key(code, keys.ctrl, &mut self.stage) || in_lists(&mut self.stage)) {
            return true;
        }
        if is_free && code == KeyCode::Escape && self.stage.interface.escape() {
            return true;
        }
        if is_free && code == KeyCode::Tab && !keys.ctrl && !keys.alt && self.stage.interface.turn(keys.shift) {
            return true;
        }
        if is_free && self.turns() {
            let plain = Combo::new(code, Held::default()).and_then(|key| self.action_bars.meaning(key, &self.stage));
            match plain {
                _ if keys::way(code).is_some_and(|way| !way.is_diagonal()) => return false,
                Some(Does::Deed(Deed::Go(way))) if !way.is_diagonal() => {
                    self.turn(way);
                    return true;
                }
                _ => {}
            }
        }
        match self.hears(code, keys, event.repeat) {
            Heard::Bars => true,
            Heard::Deed(deed) => {
                if let Deed::Go(way) = deed {
                    if self.walking.insert(code, way).is_none() {
                        self.walk(way);
                    }
                } else if !event.repeat || deed.repeats() {
                    self.does(events, deed);
                }
                // Escape also leaves the field of the chat.
                code != KeyCode::Escape
            }
            Heard::Nothing => is_free && is_only_chosen(code, keys),
        }
    }

    /// Before there is a character in the game, the keys are the first ones.
    fn does_outside(&mut self, events: &ActiveEventLoop, code: KeyCode, keys: Held, is_repeat: bool) -> bool {
        if self.stage.interface.keyboard() == Keyboard::Interface {
            return false;
        }
        let does = Combo::new(code, keys).and_then(|combo| Hotkeys::default().does(combo, true));
        let Some(Does::Deed(deed)) = does.filter(|does| matches!(does, Does::Deed(deed) if deed.is_anywhere())) else {
            return false;
        };
        if !is_repeat {
            self.does(events, deed);
        }
        true
    }

    pub(super) fn does(&mut self, events: &ActiveEventLoop, deed: Deed) {
        let mut interface = |key| self.stage.interface.key(key, false);
        match deed {
            Deed::AttackFirst => self.attack(Other::First),
            Deed::AttackNext => self.attack(Other::Next),
            Deed::AttackPrevious => self.attack(Other::Previous),
            Deed::ToggleSide(side) => self.action_bars.toggle_side(side, &mut self.stage, &self.layouts),
            Deed::ToggleBar(bar) => self.action_bars.toggle_bar(bar, &mut self.stage, &self.layouts),
            Deed::SendLine => drop(interface(Key::Enter)),
            Deed::TurnChatOff => self.stage.change(MODE, "off".into()),
            Deed::TurnChatOn => self.stage.change(MODE, "on".into()),
            Deed::ChatOnce => self.stage.change(MODE, "temporary".into()),
            Deed::CopyText => drop(edit("copy", &mut self.stage.interface)),
            Deed::SelectAll => drop(edit("select-all", &mut self.stage.interface)),
            Deed::CloseChannel => self.talk_to(Channel::Close),
            Deed::NextChannel => self.talk_to(Channel::Next),
            Deed::PreviousChannel => self.talk_to(Channel::Previous),
            Deed::ListChannels => self.talk_to(Channel::List),
            Deed::OpenHelp => self.talk_to(Channel::Help),
            Deed::ShowServer => self.talk_to(Channel::Server),
            Deed::ShowDefault => self.talk_to(Channel::Default),
            Deed::ClearOldest => {
                if let Some(talk) = &mut self.talk {
                    talk.clear_oldest();
                }
            }
            Deed::ToggleChase => self.fight(|chases, _| GameCommand::Chase(!chases)),
            Deed::ToggleSecure => self.fight(|_, is_secure| GameCommand::Secure(!is_secure)),
            Deed::SortByHand => self.containers.toggle_manual(&mut self.stage),
            Deed::CenterMap => self.move_map_by(GameCommand::ScrollMap(0, 0)),
            Deed::ScrollMap(x, y) => self.move_map_by(GameCommand::ScrollMap(x, y)),
            Deed::ZoomMap(steps) => self.move_map_by(GameCommand::ZoomMap(steps)),
            Deed::MoveFloor(floors) => self.minimap.move_floor(floors),
            // It is done where the key is known, to stop with it.
            Deed::Go(_) => {}
            Deed::Stop => self.stop(),
            Deed::Leave => {
                self.left_at = Some(Instant::now());
                self.with_session(|session| {
                    session.leave();
                });
            }
            Deed::NextPreset => self.choose_preset(true),
            Deed::PreviousPreset => self.choose_preset(false),
            Deed::ToggleSound => self.sound.toggle(&mut self.stage),
            Deed::ToggleFullscreen => self.toggle("options.fullscreen"),
            Deed::ToggleNames => {
                let is_shown = ["options.own.shown", "options.others.shown"].map(|path| self.stage.is_true(path));
                for path in ["options.own.shown", "options.others.shown"] {
                    self.stage.change(path, (is_shown == [false, false]).into());
                }
            }
            Deed::ToggleBattle => self.battle.toggle(&mut self.stage),
            Deed::OpenBattle => self.stage.change("layout.battle.more", true.into()),
            Deed::ToggleParty => self.battle.toggle_party(&mut self.stage),
            Deed::ToggleSkills => self.toggle_window("skills"),
            Deed::ToggleSpellList => self.toggle_window("spell-list"),
            Deed::OpenHighscores => self.toggle_window(highscores::WINDOW),
            Deed::ToggleVips => self.toggle_window(vips::WINDOW),
            Deed::ToggleGuild => self.toggle_window("guild"),
            Deed::ToggleCyclopedia => self.toggle_window("cyclopedia"),
            Deed::OpenItems => self.open_cyclopedia("items"),
            Deed::OpenBestiary => self.open_cyclopedia("bestiary"),
            Deed::OpenCharms => self.open_cyclopedia("charms"),
            Deed::OpenMap => self.open_cyclopedia("map"),
            Deed::OpenCharacter => self.open_cyclopedia("character"),
            Deed::OpenArchive => self.open_cyclopedia("archive"),
            Deed::OpenBosstiary => self.open_cyclopedia("bosstiary"),
            Deed::OpenBossSlots => self.open_cyclopedia("boss-slots"),
            Deed::OpenPrey => self.toggle_window(prey::WINDOW),
            Deed::OpenTaskBoard => self.toggle_window(tasks::WINDOW),
            Deed::OpenForge => self.toggle_window(forge::WINDOW),
            Deed::OpenWheel => self.toggle_window(wheel::WINDOW),
            Deed::OpenProficiency => self.toggle_window(proficiency::WINDOW),
            // The server opens it.
            Deed::OpenRewards => self.stage.change("reward-choice.open", true.into()),
            Deed::OpenSocial(page) => self.open_social(page),
            Deed::ToggleKillTracker => self.toggle_window("kill-tracker"),
            Deed::ToggleBosstiaryTracker => self.toggle_window("bosstiary-tracker"),
            Deed::ToggleBossCooldowns => self.toggle_window("boss-cooldowns"),
            Deed::ToggleBestiaryTracker => self.toggle_window("bestiary-tracker"),
            Deed::ToggleImbuementTracker => self.toggle_window("imbuement-tracker"),
            Deed::ToggleQuestLog => self.toggle_window("quest-log"),
            Deed::ToggleQuestTracker => self.toggle_window("quest-tracker"),
            Deed::ToggleUnjust => self.toggle_window(pvp::UNJUST),
            Deed::ToggleAnalyser(window) => self.toggle_window(window),
            Deed::ToggleBot => Runner::toggle(&mut self.stage),
            Deed::OpenBot => self.toggle_window(bot::WINDOW),
            Deed::LootNearby => self.ask(vec![Order::LootNearby]),
            Deed::ManageLoot => self.toggle_window("manage-containers"),
            Deed::OpenOptions => self.toggle_window("options"),
            Deed::OpenHotkeys => self.open_page("hotkeys"),
            Deed::OpenButtonHotkeys => self.open_page("button-hotkeys"),
            Deed::OpenCustomHotkeys => self.open_page("custom-hotkeys"),
            Deed::ToggleInspector => self.toggle_window("inspector"),
            Deed::ToggleSecondWindow => {
                if let Err(error) = self.toggle_second(events) {
                    eprintln!("the second window did not open: {error}");
                }
            }
        }
    }

    /// The same key closes it again.
    fn open_social(&mut self, page: &'static str) {
        if self.stage.interface.is_open(social::WINDOW) && self.stage.text(social::TAB) == page {
            self.stage.close(social::WINDOW);
            return;
        }
        self.stage.change(social::TAB, page.into());
        self.stage.open_window(social::WINDOW);
    }

    fn open_cyclopedia(&mut self, tab: &str) {
        self.stage.change("cyclopedia-choice.tab", tab.into());
        self.stage.open_window("cyclopedia");
    }

    pub(super) fn stop(&mut self) {
        self.minimap.give_up();
        self.with_session(|session| {
            session.ask(Order::Stop);
        });
    }

    fn attack(&mut self, other: Other) {
        let Some((_, Shown::Session(session))) = &mut self.map else { return };
        let game = &session.game;
        let creature = self.battle.beside(other, &game.state, &game.fight);
        let order = creature.and_then(|creature| game.fight.order_of(GameCommand::Attack(creature), &game.state));
        self.ask(order.into_iter().collect());
    }

    fn fight(&mut self, command: impl Fn(bool, bool) -> GameCommand) {
        self.with_session(|session| {
            let tactics = session.game.fight.tactics();
            let command = command(tactics.chases, tactics.is_secure);
            if let Some(order) = session.game.fight.order_of(command, &session.game.state) {
                session.ask(order);
            }
        });
    }

    fn talk_to(&mut self, channel: Channel) {
        if let (Some(talk), Some((_, Shown::Session(session)))) = (&mut self.talk, &mut self.map) {
            talk.go(channel, session);
            self.session_at = Some(Instant::now());
        }
    }

    fn move_map_by(&mut self, command: GameCommand) {
        self.minimap.obey(command, Instant::now(), &mut self.stage);
    }

    fn choose_preset(&mut self, is_after: bool) {
        let told = self.action_bars.choose_beside(is_after, &self.stage, &self.layouts);
        self.refuse(told.as_deref());
    }

    fn toggle(&mut self, path: &str) {
        let is_on = self.stage.is_true(path);
        self.stage.change(path, (!is_on).into());
    }

    fn open_page(&mut self, page: &str) {
        self.stage.change("options.page", page.into());
        if !self.stage.interface.is_open("options") {
            self.stage.open_window("options");
        }
    }

    fn toggle_window(&mut self, window: &str) {
        if self.stage.interface.is_open(window) {
            self.stage.interface.close(window);
        } else {
            self.stage.open_window(window);
        }
    }
}

/// Keys that the fields would understand by themselves, and that only do what the player chose for them.
fn is_only_chosen(code: KeyCode, keys: Held) -> bool {
    match code {
        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Tab => true,
        KeyCode::KeyA | KeyCode::KeyC => keys.ctrl && !keys.alt,
        _ => false,
    }
}
