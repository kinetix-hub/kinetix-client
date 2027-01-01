// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is below the login, told by the site: an advice, the events, and the creature and the boss of the day. The
//! window of the calendar opens from there.

mod calendar;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use kinetix_net::{Advice, Bulletin, Posted};
use kinetix_protocol::Outfit;
use kinetix_ui::Value;

use crate::clock;
use crate::configuration::Configuration;
use crate::game::Game;
use crate::map::MapView;
use crate::pictures::figures::Posed;
use crate::stage::Stage;
use calendar::{Calendar, LAST_MONTH};

pub const WINDOW: &str = "lobby";
const CALENDAR: &str = "event-calendar";
const DATA: &str = "lobby";
/// The pictures of who is boosted, as large as two tiles.
const PICTURES: [&str; 2] = ["lobby-creature", "lobby-boss"];
const PICTURE_SIZE: (u32, u32) = (64, 64);
/// The month that the player turned to, counted from the one of now.
const MONTH: &str = "calendar-choice.month";
/// How long its border takes to light up when something is new, and to go out, and how many times.
const BREATH: Duration = Duration::from_secs(2);
const BREATHS: u32 = 10;
const BREATH_STEP: Duration = Duration::from_millis(40);
/// The longest wait for an event to begin: the clock of the computer may be set meanwhile.
const LOOKS: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Lobby {
    asked: Option<Bulletin>,
    calendar: Calendar,
    advice: Vec<Advice>,
    /// The last one that was shown.
    told: Option<usize>,
    boosted: (u16, u16),
    /// The files of the game, open for the boosted creatures. Who enters goes on with them.
    pub files: Option<(MapView, Game)>,
    /// They were already looked for.
    has_looked: bool,
    is_stale: bool,
    language: String,
    /// When the border began to light up, which happens once.
    breathes: Option<Instant>,
    has_breathed: bool,
    border: Option<u8>,
    changes_at: Option<Instant>,
    was_open: bool,
    month: u32,
}

impl Lobby {
    /// Asks the site again each time that the player is before the game.
    pub fn open(&mut self, configuration: Option<&Configuration>, stage: &mut Stage, wake: impl Fn() + Send + 'static) {
        if let Some(configuration) = configuration {
            let (login, advice) = (configuration.login.clone(), configuration.advice.clone());
            self.asked = Bulletin::start(login, advice, wake)
                .inspect_err(|error| eprintln!("the news of the site are not known: {error}"))
                .ok();
        }
        (self.has_looked, self.has_breathed, self.border) = (false, false, None);
        self.tell(clock::now().into());
        stage.change(DATA, Value::Nil);
        stage.open_window(WINDOW);
    }

    pub fn close(&mut self, stage: &mut Stage) {
        (self.asked, self.changes_at, self.breathes) = (None, None, None);
        stage.close(WINDOW);
        stage.close(CALENDAR);
        if let Some(pictures) = &mut stage.pictures {
            PICTURES.into_iter().for_each(|name| pictures.figures.hide(name));
        }
        for data in [DATA, "calendar", "calendar-choice"] {
            stage.change(data, Value::Nil);
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        let breath = self.breathes.map(|_| Instant::now() + BREATH_STEP);
        breath.into_iter().chain(self.changes_at).min()
    }

    /// Who is boosted today. Without the files of the game, or without anyone, there is a question mark.
    pub fn show_boosted(&mut self, open: impl FnOnce() -> anyhow::Result<(MapView, Game)>, stage: &mut Stage) {
        let wants = self.boosted != (0, 0) && stage.pictures.is_none() && stage.interface.is_open(WINDOW);
        if !wants || std::mem::replace(&mut self.has_looked, true) {
            return;
        }
        self.files = self.files.take().or_else(|| open().inspect_err(|error| eprintln!("{error:#}")).ok());
        let Some((view, game)) = &self.files else { return };
        match view.pictures() {
            Ok(pictures) => stage.see_things(pictures),
            Err(error) => eprintln!("the creature of the day is not seen: {error:#}"),
        }
        let today = [("creature", self.boosted.0), ("boss", self.boosted.1)];
        for ((name, number), picture) in today.into_iter().zip(PICTURES) {
            let race = game.races.find(number).filter(|_| number > 0);
            stage.change(&format!("{DATA}.{name}"), race.map_or(Value::Nil, |race| race.name.to_string().into()));
            let (Some(race), Some(pictures)) = (race, &mut stage.pictures) else { continue };
            let item = if race.outfit == 0 { race.item } else { 0 };
            let (look, colors, addons) = (race.outfit, race.colors, race.addons);
            let outfit = Outfit { look, item, colors, addons, ..Outfit::default() };
            let posed = Posed { outfit, walks: true, is_centered: true, ..Posed::default() };
            pictures.figures.show(picture, PICTURE_SIZE, posed);
        }
    }

    pub fn update(&mut self, now: Instant, stage: &mut Stage) {
        if !stage.interface.is_open(WINDOW) {
            return;
        }
        let seconds = clock::now();
        while let Some((about, answer)) = self.asked.as_ref().and_then(Bulletin::next) {
            match answer {
                Ok(posted) => self.hear(posted, seconds),
                // Who plays without a site, or with one that does not know these, only sees less.
                Err(error) => eprintln!("the {about} of the site are not known: {error}"),
            }
        }
        if self.language != stage.interface.language() {
            stage.interface.language().clone_into(&mut self.language);
            self.is_stale = true;
        }
        self.is_stale |= self.changes_at.is_some_and(|at| at <= now);
        let is_stale = std::mem::take(&mut self.is_stale);
        if is_stale {
            self.show(seconds, now, stage);
        }
        self.breathe(now, stage);
        self.turn(is_stale, seconds, stage);
    }

    fn hear(&mut self, posted: Posted, now: u32) {
        self.is_stale = true;
        match posted {
            Posted::Occasions(occasions) => self.calendar = Calendar::new(occasions),
            Posted::Boosted { creature, boss } => {
                (self.boosted, self.has_looked) = ((creature, boss), false);
            }
            Posted::Advice(advice) => {
                (self.advice, self.told) = (advice, None);
                self.tell(now.into());
            }
        }
    }

    /// Chooses another advice of those that are of now.
    fn tell(&mut self, now: i64) {
        let is_now =
            |one: &Advice| one.from.is_none_or(|from| from <= now) && one.until.is_none_or(|until| now <= until);
        let mut known: Vec<usize> = (0..).zip(&self.advice).filter(|(_, one)| is_now(one)).map(|(at, _)| at).collect();
        if known.len() > 1 {
            known.retain(|at| Some(*at) != self.told);
        }
        // Nobody needs it to be fair: each time that it is seen, it is another one.
        let pick = usize::try_from(now).unwrap_or_default().checked_rem(known.len());
        self.told = pick.and_then(|pick| known.get(pick)).copied();
        self.is_stale = true;
    }

    fn show(&mut self, seconds: u32, now: Instant, stage: &mut Stage) {
        let [on, next] = self.calendar.columns(seconds);
        let advice = self.told.and_then(|told| self.advice.get(told)).cloned();
        let word = |name: &str| stage.interface.translate(&format!("lobby.{name}"), &[]);
        let (title, text) = advice.map_or_else(|| (word("advice"), word("no-advice")), |one| (one.title, one.text));
        for (name, value) in [("title", title.into()), ("text", text.into()), ("now", on), ("next", next)] {
            stage.change(&format!("{DATA}.{name}"), value);
        }
        let is_new = self.calendar.has_new(seconds);
        if is_new && !self.has_breathed {
            self.breathes = Some(now);
        } else if !is_new {
            self.breathes = None;
        }
        self.has_breathed = is_new;
        let wait = self.calendar.changes_at(seconds).map(|at| Duration::from_secs((at - seconds).into()).min(LOOKS));
        self.changes_at = wait.map(|wait| now + wait);
    }

    /// The border goes from nothing to white and back.
    fn breathe(&mut self, now: Instant, stage: &mut Stage) {
        let light = self.breathes.and_then(|began| light(now.saturating_duration_since(began)));
        if light.is_none() {
            self.breathes = None;
        }
        let light = light.unwrap_or_default();
        if self.border.replace(light) != Some(light) {
            stage.change("lobby.border", format!("#{light:02x}{light:02x}{light:02x}{light:02x}").into());
        }
    }

    /// The month of the window of the calendar.
    fn turn(&mut self, is_stale: bool, now: u32, stage: &mut Stage) {
        let is_open = stage.interface.is_open(CALENDAR);
        let opens = is_open && !std::mem::replace(&mut self.was_open, is_open);
        if !is_open {
            return;
        }
        if opens {
            stage.change(MONTH, Value::Number(0.0));
        }
        let month = stage.value(MONTH).number().unwrap_or_default().clamp(0.0, LAST_MONTH.into()) as u32;
        if opens || is_stale || month != self.month {
            self.month = month;
            let shown = self.calendar.month(now, month, &stage.interface);
            stage.change("calendar", shown);
        }
    }
}

/// How white the border is, or `None` when it is over.
fn light(passed: Duration) -> Option<u8> {
    let whole = BREATH * 2;
    if passed >= whole * BREATHS {
        return None;
    }
    let at = (passed.as_secs_f64() % whole.as_secs_f64()) / BREATH.as_secs_f64();
    let eased = |part: f64| part * (2.0 - part);
    let light = if at < 1.0 { eased(at) } else { 1.0 - eased(at - 1.0) };
    Some((light * 255.0).round() as u8)
}
