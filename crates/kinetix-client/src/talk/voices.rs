// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is said around the character, over who said it.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use kinetix_core::Position;
use kinetix_protocol::{Message, Speech};
use kinetix_render::{Color, DrawList, Fonts, Point, Rect, TextBlock, TextStyle};
use kinetix_state::texts;
use kinetix_ui::{Interface, Value};

/// How many are seen at once, and how many texts of the same one.
const MOST_VOICES: usize = 50;
const MOST_TEXTS: usize = 10;
/// Widest text, in pixels of the interface: nine tiles.
const WIDEST: f32 = 288.0;
/// From the corner of the tile to the middle and the bottom of the text, in pixels of the world.
/// ASSUMED(15.40): as in the OTClient.
const ABOVE: (f32, f32) = (20.0, 5.0);
const OUTLINE: Color = Color::rgba(0, 0, 0, 255);

/// How the letters of the interface are.
pub struct Letters {
    pub families: std::sync::Arc<[String]>,
    pub scale: f32,
}

struct Text {
    text: String,
    since: Instant,
    until: Instant,
}

struct Said {
    who: String,
    mode: u8,
    at: Position,
    header: String,
    color: Color,
    texts: VecDeque<Text>,
    /// The letters, and the scale they were made for.
    block: Option<(TextBlock, f32)>,
}

#[derive(Default)]
pub struct Voices {
    said: VecDeque<Said>,
    has_changed: bool,
}

impl Voices {
    pub fn hear(&mut self, message: &Message, now: Instant, interface: &Interface) {
        match message {
            // Another floor or a far place: nobody is there anymore.
            Message::Map { center, .. } => {
                let is_near = |at: Position| at.x.abs_diff(center.x) < 20 && at.y.abs_diff(center.y) < 20;
                self.said.retain(|said| is_near(said.at));
                self.has_changed = true;
            }
            Message::Speech(speech) => {
                if let Some(at) = speech.at {
                    let key = match speech.mode {
                        1 | 10 => Some("chat.says"),
                        2 => Some("chat.whispers"),
                        3 => Some("chat.yells"),
                        9 => Some("chat.casts"),
                        _ => None,
                    };
                    let name = || [("name", Value::Text(speech.who.clone()))];
                    let header = key.map(|key| interface.translate(key, &name())).unwrap_or_default();
                    let variable = format!("--speech-{}", texts::speech(speech.mode).name());
                    self.add(speech, at, header, interface.color(&variable).unwrap_or(Color::WHITE), now);
                }
            }
            _ => {}
        }
    }

    fn add(&mut self, speech: &Speech, at: Position, header: String, color: Color, now: Instant) {
        let text = texts::as_heard(speech.mode, &speech.text);
        let until = now + Duration::from_millis(texts::time_shown(speech.mode, &text));
        let text = Text { text, since: now, until };
        self.has_changed = true;
        let same = |said: &&mut Said| said.at == at && said.mode == speech.mode && said.who == speech.who;
        if let Some(said) = self.said.iter_mut().find(same) {
            if said.texts.len() >= MOST_TEXTS {
                said.texts.pop_front();
            }
            said.texts.push_back(text);
            said.block = None;
            return;
        }
        if self.said.len() >= MOST_VOICES {
            self.said.pop_front();
        }
        let (who, mode) = (speech.who.clone(), speech.mode);
        self.said.push_back(Said { who, mode, at, header, color, texts: [text].into(), block: None });
    }

    /// Takes away what was there for long enough. Returns whether something changed since the last time.
    pub fn update(&mut self, now: Instant) -> bool {
        for said in &mut self.said {
            let before = said.texts.len();
            said.texts.retain(|text| text.until > now);
            if said.texts.len() != before {
                said.block = None;
                self.has_changed = true;
            }
        }
        self.said.retain(|said| !said.texts.is_empty());
        std::mem::take(&mut self.has_changed)
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.said.iter().flat_map(|said| &said.texts).map(|text| text.until).min()
    }

    pub fn oldest(&self) -> Option<Instant> {
        self.said.iter().flat_map(|said| &said.texts).map(|text| text.since).min()
    }

    pub fn clear_oldest(&mut self) {
        let oldest = self.oldest();
        let is_oldest = |said: &&mut Said| said.texts.front().map(|text| text.since) == oldest;
        if let Some(said) = self.said.iter_mut().find(is_oldest) {
            said.texts.pop_front();
            said.block = None;
        }
        self.said.retain(|said| !said.texts.is_empty());
        self.has_changed = true;
    }

    /// Paints over the map, which is at `place`. `find` tells where a tile is in it, in pixels of the screen, and how
    /// many of them each pixel of the world has.
    pub fn paint(
        &mut self,
        list: &mut DrawList,
        fonts: &mut Fonts,
        letters: &Letters,
        place: Rect,
        find: impl Fn(Position) -> Option<(Point, f32)>,
    ) {
        let scale = letters.scale;
        list.push_clip(place);
        // The newest is the closest to who said it, and the others of the same tile go over it.
        let mut taken: Vec<(Position, f32)> = Vec::new();
        for said in self.said.iter_mut().rev() {
            let Some((corner, zoom)) = find(said.at) else { continue };
            if said.block.as_ref().is_none_or(|(_, made)| *made != scale) {
                let lines = said.texts.iter().map(|text| text.text.as_str());
                let lines: Vec<_> =
                    Some(said.header.as_str()).filter(|header| !header.is_empty()).into_iter().chain(lines).collect();
                let style = TextStyle {
                    families: letters.families.clone(),
                    size: 11.0 * scale,
                    line_height: (13.0 * scale).round(),
                    weight: 700,
                    wrap: true,
                    ellipsis: false,
                };
                let block = fonts.layout(&lines.join("\n"), &style, Some((WIDEST * scale).min(place.width)));
                said.block = Some((block.aligned(0.5), scale));
            }
            let Some((block, _)) = &said.block else { continue };
            // Always whole on the map, also when who yells is far.
            let x = (corner.x + ABOVE.0 * zoom - block.width / 2.0).min(place.right() - block.width - 1.0);
            let below: f32 = taken.iter().filter(|(at, _)| *at == said.at).map(|(_, height)| height).sum();
            taken.push((said.at, block.height));
            let y = (corner.y + ABOVE.1 * zoom - block.height - below).min(place.bottom() - block.height - 1.0);
            let at = Point { x: x.max(place.x + 1.0).round(), y: y.max(place.y + 1.0).round() };
            list.outlined_text(fonts, block, at, said.color, OUTLINE);
        }
        list.pop_clip();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Position = Position { x: 100, y: 100, z: 7 };

    fn say(voices: &mut Voices, who: &str, text: &str, now: Instant) {
        let speech =
            Speech { number: 0, who: who.into(), level: 1, mode: 1, at: Some(HERE), channel: None, text: text.into() };
        voices.add(&speech, HERE, String::new(), Color::WHITE, now);
    }

    #[test]
    fn texts_of_the_same_one_join_and_go_in_order() {
        let (mut voices, start) = (Voices::default(), Instant::now());
        let later = start + Duration::from_millis(500);
        say(&mut voices, "Ana", "a", start);
        say(&mut voices, "Ana", "b", later);
        say(&mut voices, "Bo", "c", later);
        assert_eq!(voices.said.iter().map(|said| said.texts.len()).collect::<Vec<_>>(), [2, 1]);
        assert!(voices.update(later) && !voices.update(later));
        let end = voices.wake_at().unwrap();
        assert_eq!(end - start, Duration::from_millis(61 * 50));
        assert!(voices.update(end));
        assert_eq!(voices.said.iter().map(|said| said.texts.len()).collect::<Vec<_>>(), [1, 1]);
        voices.clear_oldest();
        voices.clear_oldest();
        assert!(voices.wake_at().is_none());
    }

    #[test]
    fn nothing_grows_without_end() {
        let (mut voices, now) = (Voices::default(), Instant::now());
        for number in 0..200 {
            say(&mut voices, &number.to_string(), "x", now);
            say(&mut voices, "Ana", "x", now);
        }
        assert_eq!(voices.said.len(), MOST_VOICES);
        assert!(voices.said.iter().all(|said| said.texts.len() <= MOST_TEXTS));
    }
}
