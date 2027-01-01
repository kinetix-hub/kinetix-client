// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Everything that is said: the chat, the texts over the map and what the player answers.

mod loot;
mod notices;
mod npcs;
mod spread;
mod voices;

use std::time::Instant;

use kinetix_audio::Chat as Group;
use kinetix_protocol::{Message, Order, Speech, Voice};
use kinetix_render::Rect;
use kinetix_script::ChatCommand;
use kinetix_state::texts::{self, Topic};
use kinetix_state::{Chat, Line, Tab, Time, Tint, Words};
use kinetix_ui::{Interface, Value};

use crate::map::MapView;
use crate::options::{Log, OverMap};
use crate::session::Session;
use crate::sound::group_of;
use crate::stage::{Over, Stage};
use notices::Notices;
use npcs::NpcLines;
use voices::{Letters, Voices};

/// Lines that the interface has of the shown tab; as many as the chat keeps.
const MOST_LINES: usize = 1_000;
/// Opened when a character enters, as the official client does the first time: help, world and English.
/// ASSUMED(15.40): the ones each character had open are not remembered yet.
const FIRST_CHANNELS: [u16; 3] = [HELP, 3, 4];
const HELP: u16 = 7;
const WINDOWS: [&str; 2] = ["chat", "messages"];
const CHANNELS_WINDOW: &str = "open-channel";
/// Of what is said.
const PRIVATE: u8 = 4;
const SPELL: u8 = 9;
const POTION: u8 = 52;
/// Of the texts of the game.
const LOOT: u8 = 31;
const ITEM_USE: u8 = 39;
const BOOSTED: u8 = 49;
const OFFLINE_TRAINING: u8 = 50;
const STORE: u8 = 51;

/// What the keys do with the channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    List,
    Close,
    Help,
    Default,
    Server,
    Next,
    Previous,
}

#[derive(Default)]
pub struct Talk {
    chat: Chat,
    notices: Notices,
    npcs: NpcLines,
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
    /// The name of the character, once the server says it.
    own: String,
    log: Log,
    over_map: OverMap,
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
            ("npc.lines", Value::List(Vec::new())),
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
        if self.is_seen(message) {
            self.voices.hear(message, now, interface);
            self.notices.hear(message, now);
        }
        if let Message::Channels(list) = message
            && std::mem::take(&mut self.waits_channels)
        {
            self.channels = Some(list.clone());
        }
        self.npcs.hear(message, time());
        if self.is_kept(message) {
            if let Message::Speech(Speech { mode: PRIVATE, who, .. }) = message
                && self.log.private_tabs
            {
                self.chat.open(Tab::Private(who.clone()), who);
            }
            self.has_changed |= self.chat.apply(message, time());
        }
    }

    /// Follows what the player chose to read. What was already written is only written in another way.
    pub fn follow(&mut self, log: Log, over_map: OverMap) {
        let looks = |log: &Log| (log.times, log.seconds, log.levels);
        if looks(&log) != looks(&self.log) {
            self.given = None;
            self.has_changed = true;
        }
        (self.log, self.over_map) = (log, over_map);
    }

    /// Whether the player wants it over the map. What is not a text always goes on.
    fn is_seen(&self, message: &Message) -> bool {
        let wanted = &self.over_map;
        wanted.messages
            && match message {
                Message::Speech(speech) => match speech.mode {
                    PRIVATE => wanted.private,
                    SPELL if speech.who == self.own => wanted.spells,
                    SPELL => wanted.spells_of_others,
                    POTION => wanted.potions,
                    _ => true,
                },
                Message::Text { mode, .. } => match *mode {
                    LOOT => wanted.loot,
                    ITEM_USE => wanted.item_use,
                    BOOSTED => wanted.boosted,
                    OFFLINE_TRAINING => wanted.offline_training,
                    STORE => wanted.store,
                    _ => true,
                },
                _ => true,
            }
            || matches!(message, Message::Map { .. })
    }

    /// Whether the player wants it in the chat.
    fn is_kept(&self, message: &Message) -> bool {
        if let Message::ChannelVisit { channel, .. } = message {
            return self.log.visits || !has_visits(*channel);
        }
        let (Message::Text { mode, .. } | Message::Amount { mode, .. }) = message else { return true };
        match texts::topic(*mode) {
            Topic::Info => self.log.info,
            Topic::Event => self.log.events,
            Topic::Status => self.log.status,
            Topic::StatusOfOthers => self.log.status_of_others,
            Topic::Other => true,
        }
    }

    /// The name of the character, once it is known.
    pub fn own(&self) -> &str {
        &self.own
    }

    pub fn has(&self, tab: &Tab) -> bool {
        self.chat.channel(tab).is_some()
    }

    /// Asks for the first channels when the character is in the world.
    pub fn greet(&mut self, session: &mut Session) {
        if !self.has_greeted && session.game.state.map().center().is_some() {
            self.has_greeted = true;
            session.ask(Order::KnowsExtras);
            let own = session.game.own().and_then(|own| session.game.state.creatures().get(own));
            self.own = own.map(|own| own.name.clone()).unwrap_or_default();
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
            ChatCommand::Clear(id) => {
                if let Some(tab) = self.find(&id) {
                    self.chat.clear(&tab);
                    self.given = None;
                }
            }
            ChatCommand::EditGuildMessage => {
                session.ask(Order::AskGuildMessage);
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
            ChatCommand::SayToNpcs(text) => {
                let text = text.trim().to_owned();
                if !text.is_empty() && session.ask(Order::SayToNpcs(text.clone())) {
                    self.npcs.say(&self.own, session.game.state.player().level, text, time());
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

    /// Does what a key asks for.
    pub fn go(&mut self, channel: Channel, session: &mut Session) {
        let command = match channel {
            Channel::List => ChatCommand::AskChannels,
            Channel::Close => ChatCommand::Close(id_of(self.chat.shown())),
            Channel::Help => ChatCommand::OpenChannel(HELP),
            // ASSUMED(15.40): the "default channel" is the one that is always there.
            Channel::Default => ChatCommand::Show(id_of(&Tab::Local)),
            Channel::Server => ChatCommand::Show(id_of(&Tab::Log)),
            Channel::Next => ChatCommand::ShowNext,
            Channel::Previous => ChatCommand::ShowPrevious,
        };
        self.obey(command, session);
    }

    fn find(&self, id: &str) -> Option<Tab> {
        self.chat.channels().iter().map(|channel| &channel.tab).find(|tab| id_of(tab) == id).cloned()
    }

    /// Takes away the oldest text over the map.
    pub fn clear_oldest(&mut self) {
        let (said, noticed) = (self.voices.oldest(), self.notices.oldest());
        if said.is_some_and(|said| noticed.is_none_or(|noticed| said <= noticed)) {
            self.voices.clear_oldest();
        } else {
            self.notices.clear_oldest(Instant::now());
        }
    }

    /// Paints what is said over who said it.
    pub fn paint(&mut self, over: &mut Over<'_>, view: &MapView, place: Rect) {
        let (families, scale) = over.interface.letters();
        self.voices.paint(over.list, over.fonts, &Letters { families, scale }, place, |at| view.find(at, place));
    }

    /// When some text over the map goes away.
    pub fn wake_at(&self) -> Option<Instant> {
        self.voices.wake_at().into_iter().chain(self.notices.wake_at()).min()
    }

    /// Brings the interface up to date. Returns whether the texts that the map has changed.
    pub fn show(&mut self, now: Instant, stage: &mut Stage) -> bool {
        if let Some(channels) = self.channels.take() {
            let first = channels.first().map_or(Value::Nil, |(number, _)| Value::Number((*number).into()));
            let channels = channels.into_iter().map(|(number, name)| {
                Value::map([("number", Value::Number(number.into())), ("name", Value::Text(name))])
            });
            stage.change("open-channel.list", Value::List(channels.collect()));
            stage.change("open-channel.chosen", first);
            stage.change("open-channel.name", Value::Text(String::new()));
            stage.open_window(CHANNELS_WINDOW);
        }
        if self.language != stage.interface.language() {
            stage.interface.language().clone_into(&mut self.language);
            self.given = None;
            self.has_changed = true;
            self.notices.language_changed();
        }
        self.notices.show(now, stage);
        self.npcs.show(&self.log, stage);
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
            Value::map([
                ("id", Value::Text(id_of(&channel.tab))),
                ("kind", Value::Text(kind.into())),
                ("name", Value::Text(channel.name.clone())),
                ("state", Value::Text(state.into())),
                ("is-guild", matches!(channel.tab, Tab::Channel(number) if group_of(number) == Group::Guild).into()),
                ("has-visits", matches!(channel.tab, Tab::Channel(number) if has_visits(number)).into()),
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
                    let line = written(line, &self.log, stage);
                    stage.push("chat.lines", line, MOST_LINES);
                }
            }
            _ => {
                let lines = channel.lines.iter().map(|line| written(line, &self.log, stage)).collect();
                stage.change("chat.lines", Value::List(lines));
            }
        }
        self.given = Some((channel.tab.clone(), last));
    }
}

/// Where the player may choose not to read who comes and who goes.
fn has_visits(channel: u16) -> bool {
    matches!(group_of(channel), Group::Guild | Group::TeamFinder)
}

/// Of the computer, as the official client shows.
fn time() -> Time {
    let now = jiff::Zoned::now();
    (now.hour().unsigned_abs(), now.minute().unsigned_abs(), now.second().unsigned_abs())
}

fn id_of(tab: &Tab) -> String {
    match tab {
        Tab::Local => "local".into(),
        Tab::Log => "log".into(),
        Tab::Channel(number) => format!("channel-{number}"),
        Tab::Private(name) => format!("private-{name}"),
    }
}

/// A line as it is read.
fn written(line: &Line, log: &Log, stage: &Stage) -> Value {
    let interface = &stage.interface;
    let mut is_colored = false;
    let of = |key: &str, name: &str| interface.translate(key, &[("name", Value::Text(name.to_owned()))]);
    let words = match &line.words {
        // Only the game says these, never a player.
        Words::Text(text) => interface.server_text(text),
        Words::Loot(text) => {
            let (text, has_colors) = stage.loot_text(&interface.server_text(text));
            is_colored = has_colors;
            text
        }
        // Who is not a player has no level.
        Words::Said { who, level, text } if *level > 0 && log.levels => format!("{who} [{level}]: {text}"),
        Words::Said { who, text, .. } => format!("{who}: {text}"),
        Words::Entered(who) => of("chat.entered", who),
        Words::Left(who) => of("chat.left", who),
        Words::Closed => of("chat.closed", ""),
    };
    let (hour, minute, second) = line.time;
    let text = match (log.times, log.seconds) {
        (false, _) => words,
        (true, false) => format!("{hour:02}:{minute:02} {words}"),
        (true, true) => format!("{hour:02}:{minute:02}:{second:02} {words}"),
    };
    Value::map([
        ("number", Value::Number(line.number as f64)),
        ("text", Value::Text(text)),
        (
            "color",
            Value::Text(format!(
                "var(--speech-{})",
                if is_colored && line.tint != Tint::Highlight { "white" } else { line.tint.name() }
            )),
        ),
        ("colored", is_colored.into()),
    ])
}

#[cfg(test)]
mod tests;
