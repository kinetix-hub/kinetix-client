// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which color each kind of text has and where it is shown, by the number that comes with it.

/// The colors of texts. How each one looks is written in the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    White,
    Yellow,
    Green,
    Red,
    Orange,
    /// What the player writes in private, and what others do.
    Blue,
    LightBlue,
    Highlight,
}

impl Tint {
    pub fn name(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Blue => "blue",
            Self::LightBlue => "light-blue",
            Self::Highlight => "highlight",
        }
    }
}

/// Where a text is shown over the map, one at a time in each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// Ends in the middle of the map.
    Center,
    /// Begins in the middle, one after the other: what happens to the character, and what the staff says to everyone.
    Notice,
    /// At a quarter of the height, for private messages.
    Private,
    /// The line at the bottom.
    Status,
}

/// What a text of the game looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub tint: Tint,
    pub spot: Option<Spot>,
    /// Whether it is kept in the chat.
    pub is_kept: bool,
}

/// The look of a text of the game itself.
pub fn game_text(mode: u8) -> Look {
    let (tint, spot, is_kept) = match mode {
        17 | 30 => (Tint::White, Some(Spot::Status), true),
        21 | 54 => (Tint::White, Some(Spot::Status), false),
        18 | 20 => (Tint::Red, Some(Spot::Notice), true),
        19 | 38 | 49..=51 => (Tint::White, Some(Spot::Notice), true),
        // Of the party.
        34 => (Tint::Green, Some(Spot::Notice), true),
        44 => (Tint::White, Some(Spot::Center), true),
        VALUABLE => (Tint::Highlight, Some(Spot::Status), true),
        22 | 31 | 32 | 39 => (Tint::Green, Some(Spot::Center), true),
        // Of the guild and the party, the log and the amounts, which float over the map by themselves.
        _ => (Tint::White, None, true),
    };
    Look { tint, spot, is_kept }
}

/// What a text of the game is about, for who does not want to read all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    /// What was looked at and what was found.
    Info,
    /// What happens to the character in the long run, such as a new level.
    Event,
    /// What the character loses and gains.
    Status,
    StatusOfOthers,
    /// What everyone has to know, and what is said in channels.
    Other,
}

// ASSUMED(15.40): the help of the official client says what each group is, and not every number of it.
pub fn topic(mode: u8) -> Topic {
    match mode {
        22 | 31 | 32 | 34 | 39 => Topic::Info,
        19 | 38 | 44 | 49..=51 => Topic::Event,
        21 | 23..=26 | 30 | 43 => Topic::Status,
        27..=29 => Topic::StatusOfOthers,
        _ => Topic::Other,
    }
}

/// The color of something said.
pub fn speech(mode: u8) -> Tint {
    match mode {
        4 | 10 | 11 => Tint::LightBlue,
        5 | 12 | 16 => Tint::Blue,
        8 => Tint::Highlight,
        13..=15 | 18 | 20 => Tint::Red,
        19 => Tint::White,
        36 | 37 | 52 | 53 => Tint::Orange,
        _ => Tint::Yellow,
    }
}

/// Barks and what is drunk are heard, but nobody reads them again.
pub fn is_speech_kept(mode: u8) -> bool {
    !matches!(mode, 36 | 37 | 52)
}

/// Milliseconds that a text stays on the screen.
pub fn time_shown(mode: u8, text: &str) -> u64 {
    let letters = text.chars().count() as u64;
    match mode {
        10 => 4_000 + letters * 4_000 / 256,
        _ => (letters + 60) * 50,
    }
}

/// What an NPC says, without the marks around the words it answers to: `{trade}` is `trade`.
/// The window of the talk shows them as words to press; in the chat and over the map they are like the others.
fn without_marks(text: &str) -> String {
    text.replace(['{', '}'], "")
}

/// Something said as it is read: who yells does it in capitals.
pub fn as_heard(mode: u8, text: &str) -> String {
    match mode {
        3 => text.to_uppercase(),
        10 => without_marks(text),
        _ => text.to_owned(),
    }
}

/// What is told when a creature leaves something, which says the number of each item.
pub const LOOT: u8 = 31;
/// What the client itself tells about something that the player waited for. No message has this number.
pub const VALUABLE: u8 = 200;

/// The text without the numbers that name its items: `{3031|gold coin}` is `gold coin`.
pub fn without_codes(text: &str) -> String {
    with_items(text, |_, name| name.to_owned())
}

/// The text with each item written as `write` says, which is given its number and its name.
pub fn with_items(text: &str, write: impl Fn(u16, &str) -> String) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, inside)) = rest.split_once('{') {
        clean.push_str(before);
        let item = inside.split_once('}').and_then(|(item, after)| Some((item.split_once('|')?, after)));
        match item {
            Some(((number, name), after)) if number.bytes().all(|digit| digit.is_ascii_digit()) => {
                clean.push_str(&write(number.parse().unwrap_or_default(), name));
                rest = after;
            }
            _ => {
                clean.push('{');
                rest = inside;
            }
        }
    }
    clean.push_str(rest);
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_lose_only_their_numbers() {
        assert_eq!(
            without_codes("Loot of a rat: {3031|2 gold coins}, {3607|cheese}."),
            "Loot of a rat: 2 gold coins, cheese."
        );
        let numbered = with_items("{3031|gold}, {99999|x}", |id, name| format!("{name} ({id})"));
        assert_eq!(numbered, "gold (3031), x (0)");
        for text in ["{", "a {b} c", "{x|y}", "{1|", "}{", ""] {
            assert_eq!(without_codes(text), text);
        }
    }

    // From the function of the official client that chooses where each one goes.
    #[test]
    fn only_what_is_looked_at_and_found_ends_in_the_middle() {
        let of = |spot: Spot| (0..=60).filter(|&mode| game_text(mode).spot == Some(spot)).collect::<Vec<u8>>();
        assert_eq!(of(Spot::Center), [22, 31, 32, 39, 44]);
        assert_eq!(of(Spot::Notice), [18, 19, 20, 34, 38, 49, 50, 51]);
        assert_eq!(of(Spot::Status), [17, 21, 30, 54]);
    }

    #[test]
    fn what_npcs_say_stays_longer() {
        assert_eq!(time_shown(1, "0123456789"), 3_500);
        assert_eq!(time_shown(10, &"x".repeat(64)), 5_000);
        let heard = [3, 10, 1].map(|mode| as_heard(mode, "a {trade}"));
        assert_eq!(heard, ["A {TRADE}", "a trade", "a {trade}"]);
    }
}
