// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The texts of the game over the map, one at a time in each place.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use kinetix_protocol::Message;
use kinetix_state::Tint;
use kinetix_state::texts::{self, Spot};
use kinetix_ui::Value;

use crate::stage::Stage;

const STATUS_TIME: Duration = Duration::from_secs(5);
/// Messages that wait for the one that is shown, in the places where none is lost.
const MOST_WAITING: usize = 9;

struct Text {
    /// As it came from the server.
    text: String,
    /// Said by the game and not by someone, whose words are never translated.
    is_of_game: bool,
    tint: Tint,
    time: Duration,
}

/// One place of the screen.
#[derive(Default)]
struct Place {
    shown: Option<(Text, Instant)>,
    waiting: VecDeque<Text>,
    has_changed: bool,
}

impl Place {
    fn put(&mut self, text: Text, now: Instant) {
        self.shown = Some((text, now));
        self.has_changed = true;
    }

    fn put_after(&mut self, text: Text, now: Instant) {
        if self.shown.is_none() {
            self.put(text, now);
        } else {
            if self.waiting.len() >= MOST_WAITING {
                self.waiting.pop_front();
            }
            // What waited is shown for half the time.
            self.waiting.push_back(Text { time: text.time / 2, ..text });
        }
    }

    fn ends_at(&self) -> Option<Instant> {
        self.shown.as_ref().map(|(text, since)| *since + text.time)
    }

    fn clear(&mut self, now: Instant) {
        self.shown = self.waiting.pop_front().map(|text| (text, now));
        self.has_changed = true;
    }

    fn update(&mut self, now: Instant) {
        if self.ends_at().is_some_and(|at| at <= now) {
            self.clear(now);
        }
    }
}

#[derive(Default)]
pub struct Notices {
    center: Place,
    notice: Place,
    private: Place,
    status: Place,
}

impl Notices {
    pub fn hear(&mut self, message: &Message, now: Instant) {
        let (mode, spot, tint, is_of_game, said, text) = match message {
            Message::Speech(speech) => {
                let spot = match speech.mode {
                    4 => Spot::Private,
                    13 | 15 => Spot::Notice,
                    _ => return,
                };
                (
                    speech.mode,
                    spot,
                    texts::speech(speech.mode),
                    false,
                    &speech.text,
                    format!("{}:\n{}", speech.who, speech.text),
                )
            }
            Message::Text { mode, text, .. } if !text.is_empty() => {
                let look = texts::game_text(*mode);
                let Some(spot) = look.spot else { return };
                let shown = if *mode == texts::LOOT { text.clone() } else { texts::without_codes(text) };
                (*mode, spot, look.tint, true, text, shown)
            }
            _ => return,
        };
        // The name of who says it does not count.
        let time = Duration::from_millis(texts::time_shown(mode, said));
        match spot {
            Spot::Center => self.center.put(Text { text, is_of_game, tint, time }, now),
            Spot::Status => self.status.put(Text { text, is_of_game, tint, time: STATUS_TIME }, now),
            Spot::Private => self.private.put_after(Text { text, is_of_game, tint, time }, now),
            Spot::Notice => {
                self.notice.put_after(Text { text, is_of_game, tint, time: time * 2 }, now);
            }
        }
    }

    fn places(&mut self) -> [(&'static str, &mut Place); 4] {
        [
            ("messages.center", &mut self.center),
            ("messages.notice", &mut self.notice),
            ("messages.private", &mut self.private),
            ("messages.status", &mut self.status),
        ]
    }

    pub fn language_changed(&mut self) {
        self.places().into_iter().for_each(|(_, place)| place.has_changed = true);
    }

    pub fn show(&mut self, now: Instant, stage: &mut Stage) {
        for (path, place) in self.places() {
            place.update(now);
            if std::mem::take(&mut place.has_changed) {
                let shown = place.shown.as_ref().map(|(text, _)| {
                    let words = match text.is_of_game {
                        true => stage.interface.server_text(&text.text),
                        false => text.text.clone(),
                    };
                    let (words, is_colored) = if text.is_of_game { stage.loot_text(&words) } else { (words, false) };
                    let tint = match (is_colored, text.tint) {
                        (true, Tint::Highlight) => "colored-highlight",
                        (true, _) => "colored",
                        _ => text.tint.name(),
                    };
                    Value::map([("text", Value::Text(words)), ("tint", tint.into())])
                });
                stage.change(path, shown.unwrap_or_default());
            }
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        [&self.center, &self.notice, &self.private, &self.status].into_iter().filter_map(Place::ends_at).min()
    }

    /// When the oldest one that the player can take away came. The line at the bottom goes by itself.
    pub fn oldest(&self) -> Option<Instant> {
        [&self.center, &self.notice, &self.private].into_iter().filter_map(|place| Some(place.shown.as_ref()?.1)).min()
    }

    pub fn clear_oldest(&mut self, now: Instant) {
        let oldest = self.oldest();
        for place in [&mut self.center, &mut self.notice, &mut self.private] {
            if oldest.is_some() && place.shown.as_ref().map(|(_, since)| *since) == oldest {
                return place.clear(now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use kinetix_protocol::Speech;

    use super::*;

    fn private(text: &str) -> Message {
        let (who, text) = ("Ana".to_owned(), text.to_owned());
        Message::Speech(Speech { number: 0, who, level: 8, mode: 4, at: None, channel: None, text })
    }

    fn shown(place: &Place) -> &str {
        place.shown.as_ref().map_or("", |(text, _)| &text.text)
    }

    #[test]
    fn private_messages_wait_and_the_others_replace() {
        let (mut notices, start) = (Notices::default(), Instant::now());
        for text in ["a", "b"].into_iter().chain(["c"; 20]) {
            notices.hear(&private(text), start);
            for mode in [19, 22] {
                notices.hear(&Message::Text { mode, channel: None, text: text.into() }, start);
            }
        }
        assert_eq!((shown(&notices.private), shown(&notices.center)), ("Ana:\na", "c"));
        // What happens to the character waits too, and stays for longer when nothing else is there.
        assert_eq!((shown(&notices.notice), notices.notice.waiting.len()), ("a", MOST_WAITING));
        assert_eq!(notices.notice.ends_at().unwrap() - start, Duration::from_millis(61 * 100));
        assert_eq!(notices.private.waiting.len(), MOST_WAITING);

        let first = notices.private.ends_at().unwrap();
        assert_eq!(first - start, Duration::from_millis(61 * 50));
        notices.private.update(first);
        assert_eq!(shown(&notices.private), "Ana:\nc");
        assert_eq!(notices.private.ends_at().unwrap() - first, Duration::from_millis(61 * 25));
    }

    #[test]
    fn the_oldest_goes_first_and_the_status_never() {
        let (mut notices, start) = (Notices::default(), Instant::now());
        let later = start + Duration::from_millis(10);
        notices.hear(&Message::Text { mode: 30, channel: None, text: "status".into() }, start);
        notices.hear(&private("a"), start);
        notices.hear(&Message::Text { mode: 22, channel: None, text: "center".into() }, later);
        notices.clear_oldest(later);
        assert_eq!((shown(&notices.private), shown(&notices.center)), ("", "center"));
        notices.clear_oldest(later);
        notices.clear_oldest(later);
        assert_eq!((notices.oldest(), shown(&notices.status)), (None, "status"));
    }
}
