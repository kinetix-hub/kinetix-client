// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player wrote and marked in the two pages about teams.

use kinetix_protocol::TeamTerms;
use kinetix_ui::Value;

use super::goals::KINDS;
use crate::clock;
use crate::spell_list::VOCATIONS;
use crate::stage::Stage;

/// In the order of the official client.
pub const CALLINGS: [&str; 5] = ["druid", "knight", "paladin", "sorcerer", "monk"];
/// What is read in the place of an hour that was not chosen.
pub const NO_TIME: &str = "--";

/// Nothing is written for a zero.
pub fn written(number: u16) -> Value {
    if number == 0 { "".into() } else { number.to_string().into() }
}

/// The text of a field where only digits are written.
fn digits(path: &str, stage: &mut Stage) -> u16 {
    let text = stage.text(path);
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    if digits != text {
        stage.change(path, digits.as_str().into());
    }
    // No field has room for more.
    digits.parse().unwrap_or(0_u16).min(9999)
}

/// The bit of a vocation, by its name.
fn bit(calling: &str) -> u8 {
    VOCATIONS.iter().position(|(_, name)| *name == calling).map_or(0, |place| 2 << place)
}

pub fn bit_of(vocation: u8) -> u8 {
    match crate::wares::vocation(vocation) {
        own @ 1..=5 => 1 << own,
        _ => 0,
    }
}

/// The name of a vocation, without what a character gets when it is promoted.
pub fn calling_of(vocation: u8) -> Option<&'static str> {
    CALLINGS.into_iter().find(|name| bit(name) == bit_of(vocation))
}

/// The ones that are asked for. None of them when it is all the same.
pub fn callings(mask: u8) -> Vec<&'static str> {
    let asked: Vec<_> = CALLINGS.into_iter().filter(|name| mask & bit(name) != 0).collect();
    if asked.len() == CALLINGS.len() { Vec::new() } else { asked }
}

pub fn boxes(mask: u8) -> Value {
    Value::map(CALLINGS.map(|name| (name, (mask & bit(name) != 0).into())))
}

pub fn every_kind() -> Value {
    Value::map(KINDS.map(|name| (name, true.into())))
}

pub fn has_kind(at: &str, kind: &str, stage: &Stage) -> bool {
    stage.is_true(&format!("{at}.kinds.{kind}"))
}

pub fn words(at: &str, stage: &Stage) -> String {
    stage.text(&format!("{at}.search")).to_lowercase()
}

/// The time that the player chose, which is counted only when it changes: an hour that passes is not of tomorrow.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Clock {
    hour: String,
    minute: String,
    pub at: Option<u32>,
}

impl Clock {
    /// Returns whether it is another one.
    pub fn follow(&mut self, at: &str, stage: &Stage) -> bool {
        let [hour, minute] = ["hour", "minute"].map(|name| stage.text(&format!("{at}.{name}")));
        if (&hour, &minute) == (&self.hour, &self.minute) {
            return false;
        }
        let chosen = hour.parse().ok().zip(minute.parse().ok());
        self.at = chosen.and_then(|(hour, minute)| clock::next_at(hour, minute, clock::now()));
        (self.hour, self.minute) = (hour, minute);
        true
    }

    /// The clock with the time that the server told.
    pub fn of(at: Option<u32>) -> Self {
        let Some(at) = at else { return Self { hour: NO_TIME.into(), minute: NO_TIME.into(), at: None } };
        let (_, hour, minute) = clock::of_week(at);
        // Only these minutes can be chosen.
        Self { hour: format!("{hour:02}"), minute: format!("{:02}", minute / 15 * 15), at: Some(at) }
    }

    pub fn shown(&self) -> [(&'static str, Value); 2] {
        [("hour", self.hour.as_str().into()), ("minute", self.minute.as_str().into())]
    }
}

/// Which teams are looked for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Filter {
    pub level: u16,
    pub vocations: u8,
    pub kinds: [bool; 4],
    pub size: (u16, u16),
    pub is_at_once: bool,
    /// The seconds after the time that are good too.
    pub later: u32,
    pub words: String,
}

impl Filter {
    pub fn read(at: &str, stage: &mut Stage) -> Self {
        let mut number = |name: &str| digits(&format!("{at}.{name}"), stage);
        let (level, size) = (number("level"), (number("least"), number("most")));
        Self {
            level,
            size,
            vocations: marked(at, stage),
            kinds: KINDS.map(|kind| has_kind(at, kind, stage)),
            is_at_once: stage.text(&format!("{at}.start")) == "now",
            later: stage.text(&format!("{at}.later")).parse().unwrap_or(0_u32).saturating_mul(60),
            words: words(at, stage),
        }
    }

    /// Whether a team is wanted. `taken` is how many are in it.
    pub fn lets(&self, terms: &TeamTerms, kind: &str, clock: &Clock) -> bool {
        let within = |number: u16, (least, most): (u16, u16)| number >= least && (most == 0 || number <= most);
        let is_kind = KINDS.iter().zip(self.kinds).any(|(known, is_marked)| is_marked && *known == kind);
        let is_level = self.level == 0 || within(self.level, terms.levels);
        let is_calling = self.vocations == 0 || terms.vocations == 0 || terms.vocations & self.vocations != 0;
        let sizes = [terms.size, Some(terms.places.unwrap_or_default())];
        let is_size = sizes.into_iter().flatten().any(|size| within(size, self.size));
        let is_time = match (self.is_at_once, clock.at) {
            (true, _) => terms.starts.is_none(),
            (false, Some(at)) => {
                terms.starts.is_some_and(|starts| (at..=at.saturating_add(self.later)).contains(&starts))
            }
            (false, None) => true,
        };
        is_kind && is_level && is_calling && is_size && is_time
    }
}

fn marked(at: &str, stage: &Stage) -> u8 {
    let is_marked = |name: &&str| stage.is_true(&format!("{at}.vocations.{name}"));
    CALLINGS.iter().filter(|name| is_marked(name)).fold(0, |mask, name| mask | bit(name))
}

/// What is wrong with what a team asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mistake {
    Levels,
    Free,
    Time,
    Size,
}

impl Mistake {
    pub fn name(self) -> &'static str {
        match self {
            Self::Levels => "levels",
            Self::Free => "free",
            Self::Time => "time",
            Self::Size => "size",
        }
    }
}

/// What the player asks of who comes, besides what the team is for. `accepted` is how many are in the team.
pub fn terms(at: &str, clock: &Clock, accepted: u16, stage: &mut Stage) -> Result<TeamTerms, Vec<Mistake>> {
    let mut number = |name: &str| digits(&format!("{at}.{name}"), stage);
    let levels = (number("least"), number("most"));
    let (mut size, free) = (number("size"), number("free"));
    let has_free = !stage.text(&format!("{at}.free")).is_empty();
    if size == 0 && has_free {
        size = free + 1;
    }
    let places = if has_free { Some(free) } else { (size > 1).then(|| size - 1) };
    let is_at_once = stage.text(&format!("{at}.start")) == "now";
    let wrong = [
        (levels.1 != 0 && levels.0 > levels.1, Mistake::Levels),
        (places.is_some_and(|free| size < accepted.max(1) + free), Mistake::Free),
        (!is_at_once && clock.at.is_none(), Mistake::Time),
        (size != 0 && size < accepted, Mistake::Size),
    ];
    let wrong: Vec<_> = wrong.into_iter().filter_map(|(is_wrong, what)| is_wrong.then_some(what)).collect();
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let size = Some(size).filter(|size| *size > 0);
    let starts = clock.at.filter(|_| !is_at_once);
    Ok(TeamTerms { levels, vocations: marked(at, stage), size, places, starts, ..TeamTerms::default() })
}
