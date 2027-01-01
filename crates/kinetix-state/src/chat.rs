// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What was said, in the tab where it belongs.

use std::collections::VecDeque;

use kinetix_protocol::Message;

use crate::texts::{self, Tint};

/// As in the official client.
const MOST_LINES: usize = 1_000;
/// Far more than there are channels.
const MOST_TABS: usize = 50;

/// What a tab is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tab {
    /// What is said around the character.
    Local,
    /// What the game says.
    Log,
    Channel(u16),
    /// With one other player.
    Private(String),
}

impl Tab {
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Private(one), Self::Private(other)) => one.to_lowercase() == other.to_lowercase(),
            _ => self == other,
        }
    }

    pub fn can_close(&self) -> bool {
        matches!(self, Self::Channel(_) | Self::Private(_))
    }

    /// Whether what is written here is heard around the character.
    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local | Self::Log)
    }
}

/// Hour, minute and second.
pub type Time = (u8, u8, u8);

/// What a line says. Texts of the client itself have no words here, because they depend on the language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Words {
    Text(String),
    /// What a creature left, with the number of each item: `{3031|gold coin}`.
    Loot(String),
    Said {
        who: String,
        level: u16,
        text: String,
    },
    Entered(String),
    Left(String),
    /// The server closed the channel.
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The next one always has a larger number.
    pub number: u64,
    pub time: Time,
    pub tint: Tint,
    pub words: Words,
}

#[derive(Debug)]
pub struct Channel {
    pub tab: Tab,
    /// Empty in the two that always exist.
    pub name: String,
    pub lines: VecDeque<Line>,
    /// Something was said since it was last looked at.
    pub has_news: bool,
    /// The server no longer hears what is written here.
    pub is_closed: bool,
}

impl Channel {
    fn new(tab: Tab, name: &str) -> Self {
        Self { tab, name: name.to_owned(), lines: VecDeque::new(), has_news: false, is_closed: false }
    }
}

#[derive(Debug)]
pub struct Chat {
    channels: Vec<Channel>,
    shown: Tab,
    lines: u64,
}

impl Default for Chat {
    fn default() -> Self {
        Self { channels: vec![Channel::new(Tab::Local, ""), Channel::new(Tab::Log, "")], shown: Tab::Local, lines: 0 }
    }
}

impl Chat {
    pub fn channels(&self) -> &[Channel] {
        &self.channels
    }

    /// The one that is being looked at.
    pub fn shown(&self) -> &Tab {
        &self.shown
    }

    pub fn channel(&self, tab: &Tab) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.tab.is(tab))
    }

    fn channel_mut(&mut self, tab: &Tab) -> Option<&mut Channel> {
        self.channels.iter_mut().find(|channel| channel.tab.is(tab))
    }

    /// Looks at a tab. Nothing happens when it does not exist.
    pub fn show(&mut self, tab: &Tab) {
        if let Some(channel) = self.channel_mut(tab) {
            channel.has_news = false;
            self.shown = channel.tab.clone();
        }
    }

    /// Looks at the one after or before this one, around the ends.
    pub fn show_next(&mut self, back: bool) {
        let count = self.channels.len();
        let now = self.channels.iter().position(|channel| channel.tab == self.shown).unwrap_or_default();
        let next = if back { now + count - 1 } else { now + 1 } % count;
        if let Some(tab) = self.channels.get(next).map(|channel| channel.tab.clone()) {
            self.show(&tab);
        }
    }

    /// Adds a tab, or opens again the one that was closed. False when there are already too many.
    pub fn open(&mut self, tab: Tab, name: &str) -> bool {
        if let Some(channel) = self.channel_mut(&tab) {
            channel.is_closed = false;
            return true;
        }
        let has_room = self.channels.len() < MOST_TABS;
        if has_room {
            self.channels.push(Channel::new(tab, name));
        }
        has_room
    }

    /// Takes a tab away and shows the one before it. Returns whether the server has to know.
    pub fn close(&mut self, tab: &Tab) -> bool {
        let found = self.channels.iter().position(|channel| channel.tab.is(tab) && channel.tab.can_close());
        let Some(index) = found else { return false };
        let gone = self.channels.remove(index);
        if gone.tab == self.shown {
            let before = self.channels.get(index.saturating_sub(1)).map_or(Tab::Local, |channel| channel.tab.clone());
            self.show(&before);
        }
        matches!(gone.tab, Tab::Channel(_)) && !gone.is_closed
    }

    pub fn clear(&mut self, tab: &Tab) {
        if let Some(channel) = self.channel_mut(tab) {
            channel.lines.clear();
        }
    }

    /// Writes a line in a tab, or in another when it is not open.
    pub fn write(&mut self, tab: &Tab, otherwise: &Tab, time: Time, tint: Tint, words: Words) {
        let tab = if self.channel(tab).is_some() { tab } else { otherwise };
        self.lines += 1;
        let number = self.lines;
        let shown = self.shown.clone();
        let Some(channel) = self.channel_mut(tab) else { return };
        if channel.lines.len() >= MOST_LINES {
            channel.lines.pop_front();
        }
        channel.lines.push_back(Line { number, time, tint, words });
        channel.has_news |= channel.tab != shown;
    }

    /// Keeps what a message says. Returns whether it was about the chat.
    pub fn apply(&mut self, message: &Message, time: Time) -> bool {
        match message {
            Message::Speech(speech) if texts::is_speech_kept(speech.mode) => {
                let tab = match (speech.mode, speech.channel) {
                    (4, _) => Tab::Private(speech.who.clone()),
                    (13, _) => Tab::Log,
                    (_, Some(number)) => Tab::Channel(number),
                    _ => Tab::Local,
                };
                let otherwise = if tab == Tab::Log { Tab::Log } else { Tab::Local };
                // Nobody reads a channel that is not open.
                if matches!(tab, Tab::Channel(_)) && self.channel(&tab).is_none() {
                    return false;
                }
                let text = texts::as_heard(speech.mode, &speech.text);
                let words = Words::Said { who: speech.who.clone(), level: speech.level, text };
                self.write(&tab, &otherwise, time, texts::speech(speech.mode), words);
            }
            Message::Text { mode, channel, text } => {
                let look = texts::game_text(*mode);
                if !look.is_kept || text.is_empty() {
                    return false;
                }
                let tab = channel.map_or(Tab::Log, Tab::Channel);
                let words = match *mode {
                    texts::LOOT | texts::VALUABLE => Words::Loot(text.clone()),
                    _ => Words::Text(texts::without_codes(text)),
                };
                self.write(&tab, &Tab::Log, time, look.tint, words);
            }
            Message::Amount { mode, text, .. } if !text.is_empty() => {
                let look = texts::game_text(*mode);
                self.write(&Tab::Log, &Tab::Log, time, look.tint, Words::Text(texts::without_codes(text)));
            }
            Message::ChannelOpened { channel, name } => {
                self.open(Tab::Channel(*channel), name);
            }
            Message::PrivateOpened(name) => {
                let tab = Tab::Private(name.clone());
                if self.open(tab.clone(), name) {
                    self.show(&tab);
                }
            }
            Message::ChannelClosed(number) => {
                let tab = Tab::Channel(*number);
                let Some(channel) = self.channel_mut(&tab).filter(|channel| !channel.is_closed) else { return false };
                channel.is_closed = true;
                self.write(&tab, &tab, time, Tint::Red, Words::Closed);
            }
            Message::ChannelVisit { channel, who, event: event @ (0 | 1) } => {
                let tab = Tab::Channel(*channel);
                if self.channel(&tab).is_none() {
                    return false;
                }
                let words = if *event == 0 { Words::Entered(who.clone()) } else { Words::Left(who.clone()) };
                self.write(&tab, &tab, time, Tint::White, words);
            }
            _ => return false,
        }
        true
    }
}
