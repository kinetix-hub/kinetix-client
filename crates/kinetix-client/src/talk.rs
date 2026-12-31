// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Everything that is said: the chat, the texts over the map and what the player answers.

mod notices;
mod voices;

use std::time::Instant;

use kinetix_protocol::{Message, Order, Voice};
use kinetix_render::{DrawList, Fonts, Rect};
use kinetix_script::ChatCommand;
use kinetix_state::{Chat, Line, Tab, Tint, Words};
use kinetix_ui::{Interface, Value};
use winit::keyboard::KeyCode;

use crate::map::MapView;
use crate::session::Session;
use crate::stage::Stage;
use notices::Notices;
use voices::{Letters, Voices};

/// Lines that the interface has of the shown tab; as many as the chat keeps.
const MOST_LINES: usize = 1_000;
/// Opened when a character enters, as the official client does the first time: help, world and English.
/// ASSUMED(15.40): the ones each character had open are not remembered yet.
const FIRST_CHANNELS: [u16; 3] = [HELP, 3, 4];
const HELP: u16 = 7;
const WINDOWS: [&str; 2] = ["chat", "messages"];
const CHANNELS_WINDOW: &str = "open-channel";

#[derive(Default)]
pub struct Talk {
    chat: Chat,
    notices: Notices,
    voices: Voices,
    /// Which tab the interface has, and the last line of it.
    given: Option<(Tab, u64)>,
    /// Something about the chat changed since it was given to the interface.
    has_changed: bool,
    has_greeted: bool,
    /// The player asked for the list of channels, and it did not come yet.
    waits_channels: bool,
    channels: Option<Vec<(u16, String)>>,
    /// The one of the lines that the interface has.
    language: String,
}

impl Talk {
    /// Begins with nothing said yet, also in the interface.
    pub fn new(stage: &mut Stage) -> Self {
        for (path, value) in [
            ("chat.lines", Value::List(Vec::new())),
            ("chat-input.text", Value::Text(String::new())),
            ("chat-input.voice", Value::Text("say".into())),
            ("chat-input.mode", Value::Text("on".into())),
            ("messages", Value::Nil),
        ] {
            stage.change(path, value);
        }
        Self { has_changed: true, ..Self::default() }
    }

    /// Puts the windows of the chat on the screen.
    pub fn open(stage: &mut Stage) {
        WINDOWS.iter().for_each(|window| stage.open_window(window));
    }

    pub fn close(stage: &mut Stage) {
        WINDOWS.iter().chain([&CHANNELS_WINDOW]).for_each(|window| stage.close(window));
    }

    /// Keeps what a message says, and shows it over the map.
    pub fn hear(&mut self, message: &Message, now: Instant, interface: &Interface) {
        self.voices.hear(message, now, interface);
        self.notices.hear(message, now);
        if let Message::Channels(list) = message
            && std::mem::take(&mut self.waits_channels)
        {
            self.channels = Some(list.clone());
        }
        self.has_changed |= self.chat.apply(message, time());
    }

    /// Asks for the first channels when the character is in the world.
    pub fn greet(&mut self, session: &mut Session) {
        if !self.has_greeted && session.game.state.map().center().is_some() {
            self.has_greeted = true;
            FIRST_CHANNELS.iter().for_each(|channel| {
                session.ask(Order::OpenChannel(*channel));
            });
        }
    }

    /// Does what a window asked for.
    pub fn obey(&mut self, command: ChatCommand, session: &mut Session) {
        self.has_changed = true;
        match command {
            ChatCommand::Say { text, voice } => self.say(text.trim(), &voice, session),
            ChatCommand::Show(id) => {
                if let Some(tab) = self.find(&id) {
                    self.chat.show(&tab);
                }
            }
            ChatCommand::ShowNext => self.chat.show_next(false),
            ChatCommand::ShowPrevious => self.chat.show_next(true),
            ChatCommand::Close(id) => {
                if let Some(tab) = self.find(&id)
                    && self.chat.close(&tab)
                    && let Tab::Channel(number) = tab
                {
                    session.ask(Order::CloseChannel(number));
                }
            }
            ChatCommand::AskChannels => self.waits_channels = session.ask(Order::AskChannels),
            ChatCommand::OpenChannel(number) => {
                let tab = Tab::Channel(number);
                match self.chat.channel(&tab) {
                    Some(channel) if !channel.is_closed => self.chat.show(&tab),
                    _ => {
                        session.ask(Order::OpenChannel(number));
                    }
                }
            }
            ChatCommand::OpenPrivate(name) => {
                let name = name.trim();
                if !name.is_empty() {
                    session.ask(Order::OpenPrivate(name.to_owned()));
                }
            }
        }
    }

    fn say(&mut self, text: &str, voice: &str, session: &mut Session) {
        let voice = match voice {
            "whisper" => Voice::Whisper,
            "yell" => Voice::Yell,
            _ => Voice::Say,
        };
        let (written, voice, is_open) = match text.split_once(' ').map(|(first, rest)| (first, rest.trim())) {
            Some(("#s", rest)) => (rest, Voice::Say, true),
            Some(("#w", rest)) => (rest, Voice::Whisper, true),
            Some(("#y", rest)) => (rest, Voice::Yell, true),
            _ => (text, voice, self.chat.shown().is_local()),
        };
        if written.is_empty() {
            return;
        }
        let text = written.to_owned();
        match self.chat.shown().clone() {
            _ if is_open => {
                session.ask(Order::Say(voice, text));
            }
            Tab::Channel(channel) => {
                if self.chat.channel(&Tab::Channel(channel)).is_some_and(|channel| !channel.is_closed) {
                    session.ask(Order::SayIn { channel, text });
                }
            }
            tab @ Tab::Private(_) => {
                let Tab::Private(name) = tab.clone() else { return };
                // The server does not say it back.
                if session.ask(Order::SayTo { name, text: text.clone() }) {
                    let state = &session.game.state;
                    let own = session.game.own().and_then(|own| state.creatures().get(own));
                    let who = own.map(|own| own.name.clone()).unwrap_or_default();
                    let words = Words::Said { who, level: state.player().level, text };
                    self.chat.write(&tab, &tab, time(), Tint::Blue, words);
                }
            }
            Tab::Local | Tab::Log => {}
        }
    }

    /// What a key asks for while Ctrl or Alt is down.
    pub fn shortcut(&mut self, code: KeyCode, has_alt: bool, session: &mut Session) {
        let command = match (code, has_alt) {
            (KeyCode::KeyO, false) => ChatCommand::AskChannels,
            (KeyCode::KeyE, false) => ChatCommand::Close(id_of(self.chat.shown())),
            (KeyCode::KeyT, false) => ChatCommand::OpenChannel(HELP),
            // ASSUMED(15.40): the "default channel" is the one that is always there.
            (KeyCode::KeyD, true) => ChatCommand::Show(id_of(&Tab::Local)),
            (KeyCode::KeyW, true) => return self.clear_oldest(),
            _ => return,
        };
        self.obey(command, session);
    }

    fn find(&self, id: &str) -> Option<Tab> {
        self.chat.channels().iter().map(|channel| &channel.tab).find(|tab| id_of(tab) == id).cloned()
    }

    /// Takes away the oldest text over the map.
    fn clear_oldest(&mut self) {
        let (said, noticed) = (self.voices.oldest(), self.notices.oldest());
        if said.is_some_and(|said| noticed.is_none_or(|noticed| said <= noticed)) {
            self.voices.clear_oldest();
        } else {
            self.notices.clear_oldest(Instant::now());
        }
    }

    /// Paints what is said over who said it.
    pub fn paint(
        &mut self,
        list: &mut DrawList,
        fonts: &mut Fonts,
        interface: &Interface,
        view: &MapView,
        place: Rect,
    ) {
        let (families, scale) = interface.letters();
        self.voices.paint(list, fonts, &Letters { families, scale }, place, |at| view.find(at, place));
    }

    /// When some text over the map goes away.
    pub fn wake_at(&self) -> Option<Instant> {
        self.voices.wake_at().into_iter().chain(self.notices.wake_at()).min()
    }

    /// Brings the interface up to date. Returns whether the texts that the map has changed.
    pub fn show(&mut self, now: Instant, stage: &mut Stage) -> bool {
        self.notices.show(now, stage);
        if let Some(channels) = self.channels.take() {
            let first = channels.first().map_or(Value::Nil, |(number, _)| Value::Number((*number).into()));
            let channels = channels
                .into_iter()
                .map(|(number, name)| map([("number", Value::Number(number.into())), ("name", Value::Text(name))]));
            stage.change("open-channel.list", Value::List(channels.collect()));
            stage.change("open-channel.chosen", first);
            stage.change("open-channel.name", Value::Text(String::new()));
            stage.open_window(CHANNELS_WINDOW);
        }
        if self.language != stage.interface.language() {
            stage.interface.language().clone_into(&mut self.language);
            self.given = None;
            self.has_changed = true;
        }
        if std::mem::take(&mut self.has_changed) {
            self.show_tabs(stage);
            self.show_lines(stage);
        }
        self.voices.update(now)
    }

    fn show_tabs(&self, stage: &mut Stage) {
        let shown = self.chat.shown();
        let tabs = self.chat.channels().iter().map(|channel| {
            let kind = match channel.tab {
                Tab::Local => "local",
                Tab::Log => "log",
                Tab::Channel(_) => "channel",
                Tab::Private(_) => "private",
            };
            let state = match channel {
                _ if channel.tab == *shown => "current",
                _ if channel.has_news => "news",
                _ => "idle",
            };
            map([
                ("id", Value::Text(id_of(&channel.tab))),
                ("kind", Value::Text(kind.into())),
                ("name", Value::Text(channel.name.clone())),
                ("state", Value::Text(state.into())),
            ])
        });
        stage.change("chat.tabs", Value::List(tabs.collect()));
        stage.change("chat.shown", Value::Text(id_of(shown)));
        stage.change("chat.can-close", Value::Bool(shown.can_close()));
        stage.change("chat.is-local", Value::Bool(shown.is_local()));
    }

    fn show_lines(&mut self, stage: &mut Stage) {
        let Some(channel) = self.chat.channel(self.chat.shown()) else { return };
        let last = channel.lines.back().map_or(0, |line| line.number);
        match &self.given {
            Some((tab, given)) if *tab == channel.tab => {
                let new = channel.lines.iter().rev().take_while(|line| line.number > *given).count();
                for line in channel.lines.iter().skip(channel.lines.len() - new) {
                    let line = written(line, &stage.interface);
                    stage.push("chat.lines", line, MOST_LINES);
                }
            }
            _ => {
                let lines = channel.lines.iter().map(|line| written(line, &stage.interface)).collect();
                stage.change("chat.lines", Value::List(lines));
            }
        }
        self.given = Some((channel.tab.clone(), last));
    }
}

/// Of the computer, as the official client shows.
fn time() -> (u8, u8) {
    let now = jiff::Zoned::now();
    (now.hour().unsigned_abs(), now.minute().unsigned_abs())
}

fn id_of(tab: &Tab) -> String {
    match tab {
        Tab::Local => "local".into(),
        Tab::Log => "log".into(),
        Tab::Channel(number) => format!("channel-{number}"),
        Tab::Private(name) => format!("private-{name}"),
    }
}

fn map<const COUNT: usize>(parts: [(&str, Value); COUNT]) -> Value {
    Value::Map(parts.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

/// A line as it is read.
fn written(line: &Line, interface: &Interface) -> Value {
    let of = |key: &str, name: &str| interface.translate(key, &[("name", Value::Text(name.to_owned()))]);
    let words = match &line.words {
        Words::Text(text) => text.clone(),
        // Who is not a player has no level.
        Words::Said { who, level: 0, text } => format!("{who}: {text}"),
        Words::Said { who, level, text } => format!("{who} [{level}]: {text}"),
        Words::Entered(who) => of("chat.entered", who),
        Words::Left(who) => of("chat.left", who),
        Words::Closed => of("chat.closed", ""),
    };
    let (hour, minute) = line.time;
    map([
        ("number", Value::Number(line.number as f64)),
        ("text", Value::Text(format!("{hour:02}:{minute:02} {words}"))),
        ("color", Value::Text(format!("var(--speech-{})", line.tint.name()))),
    ])
}

#[cfg(test)]
mod tests;
