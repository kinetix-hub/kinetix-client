// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window that tells what came of a fusion or a transfer. It takes its time, as in the official client.

use std::time::{Duration, Instant};

use kinetix_protocol::{ForgeLuck, ForgeResult};
use kinetix_ui::{Interface, Value};

use super::bench::Cost;
use super::shown::{thing, with};
use crate::dragon;
use crate::stage::Stage;

pub const WINDOW: &str = "forge-result";
const DATA: &str = "forge-result";

/// What luck can give, as things: dust, cores and gold.
const DUST: u16 = 37_160;
const CORE: u16 = 37_110;
const GOLD: u16 = 3031;
const COINS: u32 = 100;

/// In milliseconds from when the window opens: nothing, then the first thing blinks, slowly and fast, while the arrows
/// fill and empty, each after the other. Then both are covered by a color, which goes away.
const BLINKS: u64 = 1000;
const BLINK: u64 = 200;
const BLINKS_FAST: u64 = BLINKS + 1600;
const BLINK_FAST: u64 = 100;
const ARROW: u64 = 400;
const TURNS: u64 = BLINKS + 2400;
const FADES: u64 = TURNS + 100;
const FADE: u64 = 1000;
const ENDS: u64 = FADES + FADE;
/// How long each picture of the fading lasts.
const PICTURE: u64 = 33;

/// The colors that cover the things, from the official style.
const WHITE: &str = "#ffffff";
const RED: &str = "#a40f0f";

struct Shown {
    result: ForgeResult,
    /// What was paid for it.
    cost: Cost,
    opened: Instant,
    /// What luck gave is seen, after what came of it.
    is_lucky_page: bool,
}

#[derive(Default)]
pub struct Results {
    shown: Option<Shown>,
    wake: Option<Instant>,
}

/// What is seen at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Moment {
    /// How much of the first thing is covered, from 0 to 1.
    covered: f64,
    arrows: [bool; 3],
    has_turned: bool,
    has_ended: bool,
    /// Until when it stays like this.
    left: u64,
}

fn moment(now: u64) -> Moment {
    let (covered, until) = match now {
        ..BLINKS => (0.0, BLINKS),
        BLINKS..TURNS => {
            let (begin, blink) = if now < BLINKS_FAST { (BLINKS, BLINK) } else { (BLINKS_FAST, BLINK_FAST) };
            let turn = (now - begin) / blink;
            (if turn.is_multiple_of(2) { 1.0 } else { 0.0 }, begin + (turn + 1) * blink)
        }
        TURNS..FADES => (1.0, FADES),
        FADES..ENDS => {
            let done = (now - FADES) as f64 / FADE as f64;
            (1.0 - done * done, (now + PICTURE).min(ENDS))
        }
        _ => (0.0, now),
    };
    let filled = |arrow: u64| (BLINKS + arrow * ARROW..BLINKS + (arrow + 3) * ARROW).contains(&now);
    Moment {
        covered,
        arrows: [filled(1), filled(2), filled(3)],
        has_turned: now >= TURNS,
        has_ended: now >= ENDS,
        left: until.saturating_sub(now),
    }
}

impl Results {
    pub fn open(&mut self, result: ForgeResult, cost: Cost, now: Instant, stage: &mut Stage) {
        self.shown = Some(Shown { result, cost, opened: now, is_lucky_page: false });
        stage.open_window(WINDOW);
    }

    pub fn close(&mut self, stage: &mut Stage) {
        *self = Self::default();
        stage.change(DATA, Value::Nil);
        stage.close(WINDOW);
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.wake
    }

    /// The button was pressed: what luck gave comes before the end.
    pub fn go_on(&mut self, now: Instant, stage: &mut Stage) {
        let Some(shown) = &mut self.shown else { return };
        if !moment(passed(shown, now)).has_ended {
            return;
        }
        if shown.result.luck != ForgeLuck::None && !shown.is_lucky_page {
            shown.is_lucky_page = true;
        } else {
            self.close(stage);
        }
    }

    pub fn update(&mut self, now: Instant, stage: &mut Stage) {
        self.wake = None;
        if !stage.interface.is_open(WINDOW) {
            self.shown = None;
        }
        let Some(shown) = &self.shown else { return };
        let at = moment(passed(shown, now));
        let (dragon, blink) = dragon::picture(now.saturating_duration_since(shown.opened));
        let wait = if at.has_ended { blink } else { blink.min(Duration::from_millis(at.left.max(1))) };
        self.wake = Some(now + wait);
        let seen = view(shown, at, dragon, &stage.interface);
        if stage.value(DATA) != seen {
            stage.change(DATA, seen);
        }
    }
}

fn passed(shown: &Shown, now: Instant) -> u64 {
    now.saturating_duration_since(shown.opened).as_millis() as u64
}

fn covered(thing: Value, color: &str, how_much: f64) -> Value {
    if how_much <= 0.0 {
        return thing;
    }
    with(with(thing, "cover", color.into()), "covered", Value::Number(how_much))
}

fn view(shown: &Shown, at: Moment, dragon: u32, interface: &Interface) -> Value {
    let ForgeResult { is_transfer, converges, worked, before, after, luck } = shown.result;
    let stays_first = !is_transfer && !worked;
    let first = covered(thing(before), WHITE, at.covered);
    // What a fusion may give is a secret until then. What gets a tier is known, but has none yet.
    let second = match (at.has_turned, is_transfer) {
        (false, true) => thing((after.0, 0)),
        (false, false) => with(thing(after), "is-shadow", true.into()),
        (true, _) => covered(thing(after), if worked || is_transfer { WHITE } else { RED }, at.covered),
    };
    let goes_on = luck != ForgeLuck::None && !shown.is_lucky_page;
    let (given, words) = if shown.is_lucky_page { gift(shown, interface) } else { (Value::Nil, String::new()) };
    let work = if is_transfer { "transfer" } else { "fusion" };
    let work = format!("{}{work}", if converges { "converged-" } else { "" });
    let arrows = at.arrows.map(|is_filled| Value::from(if is_filled { "filled" } else { "empty" }));
    Value::map([
        ("dragon", dragon.into()),
        ("before", if stays_first { "fusion-failed".into() } else { work.clone().into() }),
        ("work", work.into()),
        ("worked", (worked || is_transfer).into()),
        ("first", if at.has_turned && !stays_first { Value::Nil } else { first }),
        ("second", if at.has_turned && stays_first { Value::Nil } else { second }),
        ("arrows", Value::List(arrows.to_vec())),
        ("has-ended", at.has_ended.into()),
        ("button", if goes_on { "next" } else { "close" }.into()),
        ("gift", given),
        ("gift-words", words.into()),
    ])
}

/// What luck gave, and what is said of it.
fn gift(shown: &Shown, interface: &Interface) -> (Value, String) {
    let of_many = |id: u16| with(thing((id, 0)), "amount", COINS.into());
    let (given, key, amount) = match shown.result.luck {
        ForgeLuck::None => (Value::Nil, "dust", 0),
        ForgeLuck::DustKept => (of_many(DUST), "dust", shown.cost.dust),
        ForgeLuck::CoresKept(1) => (of_many(CORE), "core", 1),
        ForgeLuck::CoresKept(cores) => (of_many(CORE), "cores", cores.into()),
        ForgeLuck::GoldKept => (of_many(GOLD), "gold", shown.cost.gold),
        ForgeLuck::SecondLower(id, tier) => (thing((id, tier)), "lower", 0),
        ForgeLuck::SecondKept(id, tier) => (thing((id, tier)), "kept", 0),
        ForgeLuck::SecondHigher(id, tier) => (thing((id, tier)), "higher", 0),
        ForgeLuck::TwoTiers(id, tier) => (thing((id, tier)), "two", 0),
        ForgeLuck::NothingLost(id, 0) => (thing((id, 0)), "not-lost", 0),
        ForgeLuck::NothingLost(id, tier) => (thing((id, tier)), "same-tier", 0),
        ForgeLuck::DustRefilled => (of_many(DUST), "refilled", 0),
    };
    let amount = interface.number(amount as f64);
    (given, interface.translate(&format!("forge-result.luck.{key}"), &[("amount", amount.into())]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_blinks_while_the_arrows_fill_and_empty() {
        let at = |now| {
            let moment = moment(now);
            (moment.covered, moment.arrows, moment.left)
        };
        assert_eq!(at(0), (0.0, [false; 3], 1000));
        assert_eq!(at(1000), (1.0, [false; 3], 200));
        assert_eq!(at(1200), (0.0, [false; 3], 200));
        assert_eq!(at(1400), (1.0, [true, false, false], 200));
        assert_eq!(at(2200), (1.0, [true; 3], 200));
        assert_eq!(at(2650), (1.0, [false, true, true], 50));
        assert_eq!(at(3399), (0.0, [false, false, true], 1));
        assert_eq!(at(3400), (1.0, [false; 3], 100));
        assert!((at(4000).0 - 0.75).abs() < 0.001, "it fades slowly at first");
        assert!(moment(3400).has_turned && !moment(4499).has_ended && moment(4500).has_ended);
    }
}
