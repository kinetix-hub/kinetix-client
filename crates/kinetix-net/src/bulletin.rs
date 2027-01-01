// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the site tells to everyone, before any login: the events, the creature and the boss of the day, and advice.

use std::io;
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::account::{SiteError, agent, check, post};

const ANSWERING: Duration = Duration::from_secs(10);
/// Far more than a site needs; the rest is left out.
const MOST_OCCASIONS: usize = 300;
const MOST_ADVICE: usize = 300;
const MOST_ADVICE_BYTES: u64 = 1024 * 1024;
const LONGEST_NAME: usize = 120;
const LONGEST_TEXT: usize = 2000;

/// An event of the calendar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Occasion {
    pub name: String,
    pub about: String,
    /// Seconds since 1970. It begins and ends when the server saves on these days.
    pub begins: u32,
    pub ends: u32,
    /// Of its line in the month that is seen, and in the others: `#rrggbb`.
    pub color: String,
    pub color_away: String,
    /// The lowest is the first of a day.
    pub priority: u32,
    /// It is only a picture beside the number of the day: 0 is a season, and 1 a reward.
    pub mark: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Advice {
    pub title: String,
    pub text: String,
    /// Seconds since 1970, when it has a time.
    pub from: Option<i64>,
    pub until: Option<i64>,
}

pub enum Posted {
    Occasions(Vec<Occasion>),
    /// The races of the day, 0 when there is none.
    Boosted {
        creature: u16,
        boss: u16,
    },
    Advice(Vec<Advice>),
}

/// The questions to the site. Dropping it forgets the answers.
pub struct Bulletin {
    answers: Receiver<(&'static str, Result<Posted, SiteError>)>,
}

impl Bulletin {
    /// Returns at once. `wake` is called, from another thread, at each answer. The advice has an address of its own.
    pub fn start(login: String, advice: Option<String>, wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        let (send, answers) = sync_channel(3);
        thread::Builder::new().name("bulletin".into()).spawn(move || {
            let agent = agent(ANSWERING);
            let asked = |kind: &str| {
                check(&login)?;
                let body = post(&agent, &login, &json!({ "type": kind }))?;
                serde_json::from_slice(&body).map_err(|_| SiteError::BadAnswer)
            };
            let tell = |about, answer| {
                // It only fails when nobody wants to know anymore.
                let is_wanted = send.send((about, answer)).is_ok();
                if is_wanted {
                    wake();
                }
                is_wanted
            };
            let goes_on = tell("events", asked("eventschedule").and_then(|answer| occasions(&answer)))
                && tell("boosted creatures", asked("boostedcreature").and_then(|answer| boosted(&answer)));
            if let Some(address) = advice.filter(|_| goes_on) {
                tell("advice", fetch(&agent, &address).and_then(|answer| advices(&answer)));
            }
        })?;
        Ok(Self { answers })
    }

    /// The next answer, with what it is about.
    pub fn next(&self) -> Option<(&'static str, Result<Posted, SiteError>)> {
        self.answers.try_recv().ok()
    }
}

fn fetch(agent: &ureq::Agent, address: &str) -> Result<Value, SiteError> {
    check(address)?;
    let unreachable = |error: ureq::Error| SiteError::Unreachable(error.to_string());
    let mut answer = agent.get(address).header("Accept", "application/json").call().map_err(unreachable)?;
    if !answer.status().is_success() {
        return Err(SiteError::Status(answer.status().as_u16()));
    }
    let body = answer.body_mut().with_config().limit(MOST_ADVICE_BYTES).read_to_vec().map_err(unreachable)?;
    serde_json::from_slice(&body).map_err(|_| SiteError::BadAnswer)
}

fn occasions(answer: &Value) -> Result<Posted, SiteError> {
    let list = answer.get("eventlist").and_then(Value::as_array).ok_or(SiteError::BadAnswer)?;
    Ok(Posted::Occasions(list.iter().filter_map(occasion).take(MOST_OCCASIONS).collect()))
}

/// Nothing when it has no name or no days: the others are still shown.
fn occasion(written: &Value) -> Option<Occasion> {
    let number = |name: &str| written.get(name).and_then(Value::as_u64).and_then(|number| u32::try_from(number).ok());
    let text = |name: &str| written.get(name).and_then(Value::as_str).unwrap_or_default();
    let (name, begins, ends) = (cut(text("name"), LONGEST_NAME), number("startdate")?, number("enddate")?);
    if name.is_empty() || begins == 0 || ends < begins {
        return None;
    }
    // ASSUMED(15.40): a site that does not know the marks says `isseasonal`, from before them.
    let is_season = written.get("isseasonal").and_then(Value::as_bool).unwrap_or_default();
    Some(Occasion {
        name,
        about: cut(text("description"), LONGEST_TEXT),
        begins,
        ends,
        color: color(text("colorlight")),
        color_away: color(text("colordark")),
        priority: number("displaypriority").unwrap_or_default(),
        mark: number("markertype").or(is_season.then_some(0)),
    })
}

fn boosted(answer: &Value) -> Result<Posted, SiteError> {
    if !answer.is_object() {
        return Err(SiteError::BadAnswer);
    }
    let race = |name: &str| answer.get(name).and_then(Value::as_u64).and_then(|race| race.try_into().ok()).unwrap_or(0);
    Ok(Posted::Boosted { creature: race("creatureraceid"), boss: race("bossraceid") })
}

fn advices(answer: &Value) -> Result<Posted, SiteError> {
    let list = answer.as_array().ok_or(SiteError::BadAnswer)?;
    let advice = |written: &Value| {
        let text = |name: &str| written.get(name).and_then(Value::as_str);
        let time = |name: &str| written.get(name).and_then(Value::as_i64);
        Some(Advice {
            title: cut(&plain(text("title")?), LONGEST_NAME),
            text: cut(&plain(text("richText")?), LONGEST_TEXT),
            from: time("displayAfter"),
            until: time("displayUntil"),
        })
    };
    let list = list.iter().filter_map(advice).filter(|advice| !advice.text.is_empty());
    Ok(Posted::Advice(list.take(MOST_ADVICE).collect()))
}

/// Without what cannot be seen, and no longer than there is room for.
fn cut(text: &str, longest: usize) -> String {
    let seen = text.trim().chars().filter(|letter| !letter.is_control() || *letter == '\n');
    seen.take(longest).collect()
}

/// The color goes to the style of a line, so it is nothing else than a color.
fn color(text: &str) -> String {
    let is_color = text.len() == 7
        && text.strip_prefix('#').is_some_and(|digits| digits.chars().all(|digit| digit.is_ascii_hexdigit()));
    if is_color { text.to_ascii_lowercase() } else { "#585858".to_owned() }
}

/// The words of a small page: its paragraphs and lines, without its tags and pictures.
fn plain(page: &str) -> String {
    let mut text = String::new();
    let mut rest = page;
    while let Some((before, after)) = rest.split_once('<') {
        push_words(&mut text, before);
        let (tag, after) = after.split_once('>').unwrap_or((after, ""));
        let tag = tag.trim_end_matches('/').trim().to_ascii_lowercase();
        match tag.split_whitespace().next().unwrap_or_default() {
            "br" => text.push('\n'),
            "p" if !text.trim().is_empty() => text.push_str("\n\n"),
            _ => {}
        }
        rest = after;
    }
    push_words(&mut text, rest);
    let lines: Vec<_> = text.trim().lines().map(str::trim).collect();
    lines.join("\n")
}

fn push_words(text: &mut String, written: &str) {
    for (at, word) in written.split(|letter: char| letter.is_ascii_whitespace()).enumerate() {
        if at > 0 && !text.ends_with([' ', '\n']) && !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&letters(word));
    }
}

fn letters(word: &str) -> String {
    let mut read = String::new();
    let mut rest = word;
    while let Some((before, after)) = rest.split_once('&') {
        read.push_str(before);
        let known = after.split_once(';').and_then(|(name, after)| Some((letter(name)?, after)));
        let (letter, after) = known.unwrap_or(('&', after));
        read.push(letter);
        rest = after;
    }
    read + rest
}

fn letter(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        _ => {
            let number = name.strip_prefix('#')?;
            let number = match number.strip_prefix(['x', 'X']) {
                Some(digits) => u32::from_str_radix(digits, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(number)?
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_events_that_make_sense_are_read() {
        let answer = json!({ "eventlist": [
            { "name": "Rapid Respawn", "description": "Faster.\u{7}", "startdate": 100, "enddate": 200,
              "colorlight": "#2D7400", "colordark": "red; width: 1px", "displaypriority": 5, "isseasonal": false },
            { "name": "Winter", "startdate": 100, "enddate": 100, "isseasonal": true },
            { "name": "Reward", "startdate": 100, "enddate": 100, "isseasonal": true, "markertype": 1 },
            { "name": "", "startdate": 100, "enddate": 200 },
            { "name": "Backwards", "startdate": 200, "enddate": 100 },
            { "name": "No day", "startdate": 0, "enddate": 100 },
            { "name": "Words", "startdate": "x", "enddate": 100 },
            7,
        ]});
        let Ok(Posted::Occasions(read)) = occasions(&answer) else { panic!() };
        assert_eq!(read.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["Rapid Respawn", "Winter", "Reward"]);
        assert_eq!((read[0].about.as_str(), read[0].color.as_str()), ("Faster.", "#2d7400"));
        assert_eq!(read[0].color_away, "#585858");
        assert_eq!([&read[0], &read[1], &read[2]].map(|one| one.mark), [None, Some(0), Some(1)]);
        assert!(occasions(&json!({})).is_err() && occasions(&json!([])).is_err());
    }

    #[test]
    fn a_race_that_is_not_known_is_none() {
        let read = |answer: Value| match boosted(&answer) {
            Ok(Posted::Boosted { creature, boss }) => Some((creature, boss)),
            _ => None,
        };
        assert_eq!(read(json!({ "creatureraceid": 35, "bossraceid": 70000 })), Some((35, 0)));
        assert_eq!((read(json!({ "creatureraceid": "a" })), read(json!("a"))), (Some((0, 0)), None));
    }

    #[test]
    fn a_small_page_becomes_plain_words() {
        let page = "<table><tr><td><img src=\"a.png\"></td><td><p>Tom &amp; Ana\n say &#39;hi&#39;<br />now.</p><p>Bye &x; \
                    &#xe3;</p></td></tr></table>";
        assert_eq!(plain(page), "Tom & Ana say 'hi'\nnow.\n\nBye &x; ã");
        assert_eq!(
            (plain("<"), plain("a <b"), plain("&#99999999;")),
            (String::new(), "a".into(), "&#99999999;".into())
        );
        let answer = json!([{ "title": "A", "richText": "<p>b</p>", "displayUntil": 9 }, { "title": "C" }, 1]);
        let Ok(Posted::Advice(read)) = advices(&answer) else { panic!() };
        assert_eq!(read, [Advice { title: "A".into(), text: "b".into(), from: None, until: Some(9) }]);
    }

    #[test]
    fn who_does_not_answer_only_leaves_it_empty() {
        let bulletin = Bulletin::start("http://example.com/login".into(), Some("http://127.0.0.1:9/".into()), || {});
        let bulletin = bulletin.unwrap();
        let told: Vec<_> = bulletin.answers.iter().map(|(about, answer)| (about, answer.is_err())).collect();
        assert_eq!(told, [("events", true), ("boosted creatures", true), ("advice", true)]);
    }
}
