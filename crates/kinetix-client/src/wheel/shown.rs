// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The wheel as the window draws it, and what is told of a slice or of a large perk.

use kinetix_ui::Value;

use super::board::{self, BOARD, DOMAINS, Domain, STAGES, Small};
use super::perks::{self, Tally, VESSEL};
use super::words::Words;

/// Half of the side of the wheel.
const MIDDLE: f64 = 261.0;
/// The side of the picture of a slice.
const PICTURE: f64 = 30.0;
/// How much of the light of a slice comes through: of one that is open, and of its points.
const BASE: f64 = 0x31 as f64 / 255.0;
const FILL: f64 = 0x6b as f64 / 255.0;
/// A name with more letters than these does not fit in the frames at the left.
const MOST_LETTERS: usize = 30;

/// What can be chosen in the wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Slice(usize),
    Large(Domain),
}

/// What the player can do with the points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rights {
    pub is_own: bool,
    pub can_add: bool,
    pub can_take: bool,
    pub has_premium: bool,
    /// Points that are not in the wheel.
    pub left: u32,
}

/// The light of a domain, in red, green and blue: when it is open and when it has points.
fn lights(domain: Domain) -> [[f64; 3]; 2] {
    let [base, fill]: [[u8; 3]; 2] = match domain {
        Domain::Green => [[0x46, 0xb2, 0x1c], [0x94, 0xc4, 0x12]],
        Domain::Red => [[0xae, 0x14, 0x34], [0xef, 0x1a, 0x38]],
        Domain::Blue => [[0x19, 0x8d, 0x40], [0x18, 0xcd, 0x8f]],
        Domain::Purple => [[0x84, 0x1d, 0x9e], [0xe6, 0x18, 0xda]],
    };
    [base.map(f64::from), fill.map(f64::from)]
}

fn written([red, green, blue]: [f64; 3], through: f64) -> String {
    let byte = |part: f64| part.round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}{:02x}", byte(red), byte(green), byte(blue), byte(through * 255.0))
}

/// Two lights, one over the other.
fn over((above, much): ([f64; 3], f64), (below, less): ([f64; 3], f64)) -> String {
    let less = less * (1.0 - much);
    let parts = above.into_iter().zip(below).map(|(above, below)| (above * much + below * less) / (much + less));
    let mut all = [0.0; 3];
    for (own, part) in all.iter_mut().zip(parts) {
        *own = part;
    }
    written(all, much + less)
}

fn sector(inner: f64, outer: f64, from: f64, to: f64) -> String {
    if outer > inner { format!("{inner} {outer} {from} {to}") } else { String::new() }
}

/// The place of each picture of the small perks.
fn small_picture(small: Small) -> u8 {
    match small {
        Small::Health => 0,
        Small::Mana => 1,
        Small::HealthAndMana => 2,
        Small::Capacity => 3,
        Small::Mitigation => 4,
    }
}

/// How much of a large perk has been reached, and how much its next stage needs.
fn next_stage(points: u32) -> u32 {
    let next = STAGES.iter().copied().map(u32::from).find(|least| points < *least);
    next.or(STAGES.last().copied().map(u32::from)).unwrap_or(1)
}

fn name_of(domain: Domain) -> &'static str {
    match domain {
        Domain::Green => "green",
        Domain::Red => "red",
        Domain::Blue => "blue",
        Domain::Purple => "purple",
    }
}

impl Words<'_> {
    pub fn drawing(&self, chosen: Option<Place>) -> Value {
        let slices = (0..BOARD.len()).filter_map(|at| self.slice(at, chosen)).collect();
        let corners = DOMAINS.map(|domain| self.corner(domain, chosen)).to_vec();
        Value::map([
            ("vocation", f64::from(self.vocation).into()),
            ("slices", Value::List(slices)),
            ("corners", Value::List(corners)),
        ])
    }

    fn slice(&self, at: usize, chosen: Option<Place>) -> Option<Value> {
        let (slice, points) = (BOARD.get(at)?, *self.points.get(at)?);
        let (inner, outer) = (f64::from(slice.inner()), f64::from(slice.outer()));
        let (from, to) = (f64::from(slice.from), f64::from(slice.to()));
        let part = f64::from(points) / f64::from(slice.most);
        let edge = inner + part * (outer - inner);
        let edge = if part < 0.5 { edge.ceil() } else { edge.floor() };
        let [base, fill] = lights(slice.domain);
        let is_open = board::is_open(self.points, at);
        let (x, y) = slice.middle();
        let corner = |middle: f64| (middle + MIDDLE - PICTURE / 2.0).round();
        let perk = slice.perk(self.vocation);
        // A mastery has the picture of the large perk that it is for.
        let picture = if perk == perks::MASTERY { perk + perks::large(slice.domain, self.vocation) } else { perk };
        let rest = if is_open { sector(edge, outer, from, to) } else { String::new() };
        let marked = sector(inner - 2.0_f64.min(inner), outer + 2.0, from, to);
        Some(Value::map([
            ("number", (at as f64).into()),
            ("sector", sector((inner - 1.0).max(0.0), outer + 1.0, from, to).into()),
            ("filled", sector(inner, edge, from, to).into()),
            ("light", over((base, BASE), (fill, FILL)).into()),
            ("rest", rest.into()),
            ("faint", written(base, BASE).into()),
            ("x", corner(x).into()),
            ("y", corner(y).into()),
            ("picture", f64::from(picture).into()),
            ("small", f64::from(small_picture(slice.small)).into()),
            ("is-chosen", (chosen == Some(Place::Slice(at))).into()),
            ("marked", marked.into()),
        ]))
    }

    fn corner(&self, domain: Domain, chosen: Option<Place>) -> Value {
        let [_, fill] = lights(domain);
        let points = self.reached(domain);
        // ASSUMED(15.40): the circle fills up to the next stage, as the bar does.
        let part = (f64::from(points) / f64::from(next_stage(points))).min(1.0);
        let end = part * 360.0 - 90.0;
        // Where the small light between the wheel and the corner begins.
        let blob = match domain {
            Domain::Green => 220.0,
            Domain::Red => 310.0,
            Domain::Blue => 130.0,
            Domain::Purple => 40.0,
        };
        let number = DOMAINS.iter().position(|own| *own == domain).unwrap_or_default();
        Value::map([
            ("number", (number as f64).into()),
            ("name", name_of(domain).into()),
            ("picture", f64::from(perks::large(domain, self.vocation)).into()),
            ("stage", f64::from(board::stage(points)).into()),
            ("reached", if part > 0.0 { sector(0.0, 25.0, -90.0, end) } else { String::new() }.into()),
            ("rest", if part < 1.0 { sector(0.0, 25.0, end, 270.0) } else { String::new() }.into()),
            ("blob", sector(270.0, 285.0, blob, blob + 10.0).into()),
            ("light", over((fill, FILL), (fill, FILL)).into()),
            ("faint", written(fill, FILL).into()),
            ("is-chosen", (chosen == Some(Place::Large(domain))).into()),
        ])
    }

    /// What the frames at the left tell of a place.
    pub fn told(&self, place: Place, rights: Rights) -> Value {
        match place {
            Place::Slice(at) => self.told_slice(at, rights),
            Place::Large(domain) => self.told_large(domain),
        }
    }

    fn bar(&self, points: u32, most: u32) -> [(&'static str, Value); 3] {
        let part = f64::from(points) / f64::from(most.max(1));
        let text = format!("{} / {}", self.interface.number(points.into()), self.interface.number(most.into()));
        [("bar", text.into()), ("percent", (part.min(1.0) * 100.0).into()), ("is-full", (part >= 1.0).into())]
    }

    fn told_large(&self, domain: Domain) -> Value {
        let points = self.reached(domain);
        let stage = board::stage(points);
        let [one, two, three] = STAGES.map(|least| Value::from(self.interface.number(least.into())));
        let help = self.with("selection.large-hint", &[("one", one), ("two", two), ("three", three)]);
        let [_, first, second, third] = perks::STAGE_DAMAGE.map(|damage| Value::Number(damage.into()));
        let damage = self.with("selection.large-damage", &[("one", first), ("two", second), ("three", third)]);
        let about = self.text(&format!("large-short.p{}", perks::large(domain, self.vocation)));
        let parts = [
            ("kind", Value::from("large")),
            ("help", format!("{help}\n\n{damage}").into()),
            ("name", self.large(domain).into()),
            ("is-unlocked", (stage > 0).into()),
            ("about", about.into()),
            ("details", self.large_text(domain).into()),
            ("stage", self.text(&format!("summary.stage-{stage}")).into()),
        ];
        Value::map(self.bar(points, next_stage(points)).into_iter().chain(parts))
    }

    fn told_slice(&self, at: usize, rights: Rights) -> Value {
        let (Some(slice), Some(points)) = (BOARD.get(at), self.points.get(at)) else { return Value::Nil };
        let (perk, is_unlocked) = (slice.perk(self.vocation), board::is_full(self.points, at));
        let count = self.count(perk);
        let steps = perks::augmentation(perk).filter(|own| own.spells.len() == 1);
        let name = self.perk(perk, MOST_LETTERS);
        let name = match perks::tally(perk, 1) {
            Tally::Share(_) | Tally::Number(_) if perk != VESSEL => {
                format!("{} {name}", self.tally(perks::tally(perk, 1)))
            }
            _ => name,
        };
        let twice = if perks::augmentation(perk).is_some() { "medium-steps" } else { "medium-twice" };
        let medium = format!("{}\n\n{}", self.text("selection.medium-hint"), self.text(&format!("selection.{twice}")));
        let small = format!("{}\n{}", self.text("selection.per-point"), self.small(slice.small, 1));
        // Those for more than one spell have their steps below what they are for.
        let more = perks::augmentation(perk)
            .filter(|own| own.spells.len() > 1)
            .map(|own| format!("{}\nI: {}\nII: {}", self.about(perk), self.gains(own.first), self.gains(own.second)));
        let parts = [
            ("kind", Value::from("slice")),
            ("number", (at as f64).into()),
            ("small", self.small(slice.small, (*points).into()).into()),
            ("small-help", small.into()),
            ("has-points", (*points > 0).into()),
            ("medium-help", medium.into()),
            ("name", name.into()),
            ("is-unlocked", is_unlocked.into()),
            ("about", more.unwrap_or_else(|| self.about(perk)).into()),
            ("first", steps.map_or_else(String::new, |own| self.gains(own.first)).into()),
            ("second", steps.map_or_else(String::new, |own| self.gains(own.second)).into()),
            ("has-first", (count > 0).into()),
            ("has-second", (count > 1).into()),
            ("is-vessel", (perk == VESSEL).into()),
            ("less-why", self.why_no_less(at, rights).into()),
            ("more-why", self.why_no_more(at, rights).into()),
        ];
        Value::map(self.bar((*points).into(), slice.most.into()).into_iter().chain(parts))
    }

    /// Empty when points can be taken from it.
    fn why_no_less(&self, at: usize, rights: Rights) -> String {
        let has_points = self.points.get(at).is_some_and(|points| *points > 0);
        match rights {
            Rights { can_take: false, has_premium: false, .. } => self.interface.translate("wheel.no-premium", &[]),
            Rights { can_take: false, .. } => self.text("not-here"),
            _ if !has_points => self.text("selection.empty"),
            _ if !board::can_be_emptied(self.points, at) => self.text("selection.needed"),
            _ => String::new(),
        }
    }

    /// Empty when points can go into it.
    fn why_no_more(&self, at: usize, rights: Rights) -> String {
        match rights {
            Rights { can_add: false, has_premium: false, .. } => self.text("no-premium"),
            Rights { can_add: false, .. } => self.text("not-here"),
            _ if board::is_full(self.points, at) => self.text("selection.full"),
            _ if !board::is_open(self.points, at) => self.text("selection.unreached"),
            _ if rights.left == 0 => self.text("selection.spent"),
            _ => String::new(),
        }
    }
}
