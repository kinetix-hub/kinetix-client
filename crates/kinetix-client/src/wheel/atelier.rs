// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Gem Atelier: the vessels, the gems that the character has, and what is done with them.

use kinetix_assets::Appearances;
use kinetix_protocol::{GemRequest, WheelGem};
use kinetix_ui::Value;

use super::mods::{self, QUALITIES, own_gem};
use super::prices::{self, Means, joined};
use super::told::Mod;
use super::view::View;
use super::words::Words;
use super::{choice, names, taken};
use crate::stage::Stage;

const IN_PAGE: usize = 12;
/// How many revealed gems a character has room for.
const MOST: usize = 600;
const ANY: &str = "all";
const KINDS: [&str; 3] = ["lesser", "regular", "greater"];
/// The unrevealed gems of each vocation, of the three qualities.
const UNREVEALED: [u16; 5] = [44_602, 44_605, 44_608, 44_611, 49_371];
/// The picture of a grade where there is no mod.
const NO_MOD: u32 = 8;
/// Of the pictures of the vessels: the three without a gem.
const EMPTY: u32 = 15;
/// What is left for the letters beside each coin.
const REVEAL_ROOM: f64 = 51.0;
const RESHAPE_ROOM: f64 = 36.0;
/// How many letters fit in a line beside the vessels.
const IN_LINE: usize = 16;

/// What the list shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Filter {
    sought: String,
    quality: Option<u8>,
    is_locked_only: bool,
    page: usize,
}

#[derive(Debug, Default)]
pub struct Atelier {
    pub vessel: Option<usize>,
    pub gem: Option<u16>,
    filter: Filter,
    /// A gem that was just revealed, to be found in the list.
    revealed: Option<u16>,
}

fn thing(id: u16) -> Value {
    Value::map([("id", u32::from(id).into()), ("amount", 1.into())])
}

fn unrevealed(vocation: u8, quality: u8) -> u16 {
    let first = UNREVEALED.get(usize::from(vocation).saturating_sub(1)).copied().unwrap_or_default();
    first + u16::from(quality)
}

fn vessel_of(view: &View, gem: u16) -> Option<usize> {
    view.plan.vessels.iter().position(|own| *own == Some(gem))
}

fn gem_in(view: &View, vessel: usize) -> Option<&WheelGem> {
    view.plan.vessels.get(vessel).copied().flatten().and_then(|id| own_gem(&view.wheel, id))
}

/// What the button of the vessels does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placing {
    Socket,
    Unsocket,
    Replace,
}

impl Placing {
    fn key(self) -> &'static str {
        match self {
            Self::Socket => "atelier.socket",
            Self::Unsocket => "atelier.unsocket",
            Self::Replace => "atelier.replace",
        }
    }
}

impl Atelier {
    pub fn start(stage: &mut Stage) {
        let parts: [(&str, Value); 4] = [
            ("gem-sought", "".into()),
            ("gem-quality", ANY.into()),
            ("gem-locked", false.into()),
            ("gem-page", 0.into()),
        ];
        for (name, value) in parts {
            stage.change(&choice(name), value);
        }
    }

    /// The server told which gem came of an unrevealed one.
    pub fn reveal(&mut self, gem: u16) {
        self.revealed = Some(gem);
    }

    /// Follows what was chosen in the page. Returns whether something is another than it was.
    pub fn follow(&mut self, view: &View, stage: &mut Stage) -> bool {
        let before = (self.vessel, self.gem, self.filter.clone());
        let quality = stage.text(&choice("gem-quality"));
        let quality = (0..).zip(KINDS).find(|(_, name)| *name == quality).map(|(quality, _)| quality);
        let mut filter = Filter {
            sought: stage.text(&choice("gem-sought")).trim().to_owned(),
            quality,
            is_locked_only: stage.is_true(&choice("gem-locked")),
            page: stage.number(&choice("gem-page")).map_or(0, |page| page.max(0.0) as usize),
        };
        if (&filter.sought, filter.quality, filter.is_locked_only)
            != (&self.filter.sought, self.filter.quality, self.filter.is_locked_only)
        {
            filter.page = 0;
        }
        self.filter = filter;
        if let Some(vessel) = taken(stage, "vessel").filter(|vessel| *vessel < usize::from(view.open_vessels())) {
            if self.vessel == Some(vessel) {
                (self.vessel, self.gem, self.filter.quality) = (None, None, None);
            } else {
                (self.vessel, self.filter.quality, self.filter.page) =
                    (Some(vessel), QUALITIES.get(vessel).copied(), 0);
                if let Some(gem) = gem_in(view, vessel) {
                    (self.gem, self.revealed) = (Some(gem.id), Some(gem.id));
                }
            }
        }
        if let Some(gem) = taken(stage, "gem").and_then(|gem| u16::try_from(gem).ok()) {
            if self.gem == Some(gem) {
                (self.gem, self.vessel) = (None, None);
            } else if own_gem(&view.wheel, gem).is_some() {
                (self.gem, self.vessel) = (Some(gem), vessel_of(view, gem).or(self.vessel));
            }
        }
        if let Some(gem) = self.revealed.and_then(|id| own_gem(&view.wheel, id)) {
            (self.gem, self.filter.quality) = (Some(gem.id), self.filter.quality.map(|_| gem.quality));
        }
        before != (self.vessel, self.gem, self.filter.clone()) || self.revealed.is_some()
    }

    fn placing(&self, view: &View) -> Placing {
        let held = self.vessel.and_then(|vessel| gem_in(view, vessel)).map(|gem| gem.id);
        match (held, self.gem) {
            (Some(held), Some(gem)) if held != gem => Placing::Replace,
            (Some(_), _) => Placing::Unsocket,
            (None, Some(gem)) if self.vessel.is_none() && vessel_of(view, gem).is_some() => Placing::Unsocket,
            _ => Placing::Socket,
        }
    }

    /// The gem that is chosen fits in the vessel that is chosen.
    fn fits(&self, view: &View) -> bool {
        let quality = self.gem.and_then(|id| own_gem(&view.wheel, id)).map(|gem| gem.quality);
        quality.is_some() && quality == self.vessel.and_then(|vessel| QUALITIES.get(vessel).copied())
    }

    fn can_place(&self, view: &View, means: &Means) -> bool {
        means.has_premium && means.can_change && (self.placing(view) == Placing::Unsocket || self.fits(view))
    }

    fn can_dismantle(&self, view: &View, means: &Means) -> bool {
        let gem = self.gem.and_then(|id| own_gem(&view.wheel, id));
        gem.is_some_and(|gem| {
            let is_used = [view.plan.vessels, view.wheel.vessels].iter().any(|all| all.contains(&Some(gem.id)));
            means.has_premium && means.can_change && !is_used && !gem.is_locked
        })
    }

    /// Puts the gem in the vessel, or takes it out.
    pub fn place(&mut self, view: &mut View, means: &Means) {
        if !self.can_place(view, means) {
            return;
        }
        let gem = self.gem.or_else(|| self.vessel.and_then(|vessel| gem_in(view, vessel)).map(|gem| gem.id));
        let placing = self.placing(view);
        for vessel in view.plan.vessels.iter_mut().filter(|vessel| **vessel == gem) {
            *vessel = None;
        }
        if placing != Placing::Unsocket
            && let Some(vessel) = self.vessel.and_then(|vessel| view.plan.vessels.get_mut(vessel))
        {
            *vessel = gem;
        }
    }

    /// The gem that can be dismantled now.
    pub fn to_dismantle(&self, view: &View, means: &Means) -> Option<u16> {
        self.gem.filter(|_| self.can_dismantle(view, means))
    }

    pub fn lock(&self, gem: u16, view: &View, means: &Means) -> Option<GemRequest> {
        (means.can_change && own_gem(&view.wheel, gem).is_some()).then_some(GemRequest::Lock(gem))
    }

    pub fn reshape(&self, place: usize, view: &View, means: &Means) -> Option<(u16, u8)> {
        let gem = self.gem.and_then(|id| own_gem(&view.wheel, id))?;
        let can = means.has_premium && means.can_change && !gem.is_locked && place <= usize::from(gem.quality);
        prices::of_reshape(place).filter(|price| can && means.can_pay(*price)).map(|_| (gem.id, place as u8))
    }

    pub fn reveal_one(&self, quality: usize, view: &View, means: &Means) -> Option<GemRequest> {
        let has_one = means.unrevealed.get(quality).is_some_and(|amount| *amount > 0);
        let has_gold = means.gold >= prices::of_reveal(quality);
        let can = has_one && has_gold && means.has_premium && means.can_change && view.wheel.gems.len() < MOST;
        can.then_some(GemRequest::Reveal(quality as u8))
    }

    /// What the page shows. The page that is seen goes back to the choices of the player.
    pub fn told(&mut self, words: &Words, view: &View, means: &Means, files: &Appearances) -> Value {
        let is_listed = |gem: &&WheelGem, filter: &Filter| {
            filter.quality.is_none_or(|quality| gem.quality == quality)
                && (!filter.is_locked_only || gem.is_locked)
                && words.is_sought(&filter.sought, mods_of(gem, view))
        };
        if let Some(gem) = self.revealed.and_then(|id| own_gem(&view.wheel, id)) {
            // What was sought does not hide the gem that just came.
            if !is_listed(&gem, &self.filter) {
                (self.filter.sought, self.filter.is_locked_only) = (String::new(), false);
            }
        }
        let listed: Vec<_> = view.wheel.gems.iter().filter(|gem| is_listed(gem, &self.filter)).collect();
        let last = listed.len().saturating_sub(1) / IN_PAGE;
        if let Some(at) = self.revealed.and_then(|id| listed.iter().position(|gem| gem.id == id)) {
            (self.filter.page, self.revealed) = (at / IN_PAGE, None);
        }
        self.filter.page = self.filter.page.min(last);
        let seen = listed.iter().skip(self.filter.page * IN_PAGE).take(IN_PAGE);
        self.gem = self.gem.filter(|id| seen.clone().any(|gem| gem.id == *id));
        let gems = seen.map(|gem| self.gem_told(words, view, gem)).collect();
        let pages = if listed.is_empty() { 0 } else { last + 1 };
        let amount = |amount: usize| words.amount(amount as u64);
        let page = [
            ("page", amount((self.filter.page + 1).min(pages))),
            ("pages", amount(pages)),
            ("count", amount(listed.len())),
        ];
        let can_change = means.can_change;
        Value::map([
            ("qualities", names([ANY].into_iter().chain(KINDS))),
            ("vessels", self.vessels_told(words, view)),
            ("place", self.place_told(words, view, means)),
            ("mods", self.mods_told(words, view, means)),
            ("dismantle", self.dismantle_told(words, view, means)),
            ("reveals", reveals_told(words, view, means, files)),
            ("page", words.with("atelier.page", &page).into()),
            ("last", (last as f64).into()),
            ("gems", Value::List(gems)),
            ("is-empty", listed.is_empty().into()),
            ("can-lock", can_change.into()),
            ("lock-hint", words.text(if can_change { "atelier.lock-hint" } else { "atelier.lock-zone" }).into()),
        ])
    }

    /// Writes what was changed by the client where the player chooses it.
    pub fn write_back(&self, stage: &mut Stage) {
        let quality = self.filter.quality.and_then(|quality| KINDS.get(usize::from(quality))).copied().unwrap_or(ANY);
        if self.filter.sought.is_empty() && !stage.text(&choice("gem-sought")).trim().is_empty() {
            stage.change(&choice("gem-sought"), "".into());
        }
        let parts: [(&str, Value); 3] = [
            ("gem-quality", quality.into()),
            ("gem-locked", self.filter.is_locked_only.into()),
            ("gem-page", (self.filter.page as f64).into()),
        ];
        for (name, value) in parts {
            if stage.value(&choice(name)) != value {
                stage.change(&choice(name), value);
            }
        }
    }

    fn vessels_told(&self, words: &Words, view: &View) -> Value {
        let open = usize::from(view.open_vessels());
        let told = QUALITIES.iter().enumerate().map(|(at, quality)| {
            let gem = gem_in(view, at);
            let bezel = match gem {
                // ASSUMED(15.40): the pictures follow the order of the vocations in the messages.
                Some(gem) => u32::from(view.wheel.vocation.saturating_sub(1)) * 3 + u32::from(gem.quality),
                None => EMPTY + u32::from(*quality),
            };
            let pictures = match gem {
                Some(gem) => mod_pictures(words, view, gem),
                None => (0..=*quality).map(|_| Value::map([("grade", NO_MOD.into())])).collect(),
            };
            Value::map([
                ("number", (at as f64).into()),
                ("bezel", bezel.into()),
                ("gem", gem.map_or(Value::Nil, |gem| thing(unrevealed(view.wheel.vocation, gem.quality)))),
                ("mods", Value::List(pictures)),
                ("size", (u32::from(*quality) + 1).into()),
                ("is-chosen", (self.vessel == Some(at)).into()),
                ("is-locked", (at >= open).into()),
            ])
        });
        Value::List(told.collect())
    }

    fn gem_told(&self, words: &Words, view: &View, gem: &WheelGem) -> Value {
        Value::map([
            ("id", u32::from(gem.id).into()),
            ("thing", thing(unrevealed(view.wheel.vocation, gem.quality))),
            ("is-locked", gem.is_locked.into()),
            ("is-socketed", vessel_of(view, gem.id).is_some().into()),
            ("is-chosen", (self.gem == Some(gem.id)).into()),
            ("mods", Value::List(mod_pictures(words, view, gem))),
        ])
    }

    fn place_told(&self, words: &Words, view: &View, means: &Means) -> Value {
        let can = self.can_place(view, means);
        let why = words.reasons([
            (!means.has_premium, "atelier.place-premium"),
            (!means.can_change, "atelier.place-zone"),
            // The official button does nothing then, and does not say why.
            (self.gem.is_some() && self.vessel.is_some() && !self.fits(view), "atelier.place-quality"),
        ]);
        let why = if can || self.gem.is_none() { String::new() } else { why };
        button(words.text(self.placing(view).key()), can, why)
    }

    fn dismantle_told(&self, words: &Words, view: &View, means: &Means) -> Value {
        let can = self.can_dismantle(view, means);
        let why = self.gem.and_then(|id| own_gem(&view.wheel, id)).map_or_else(String::new, |gem| {
            let is_socketed = vessel_of(view, gem.id).is_some();
            let is_worn = view.wheel.vessels.contains(&Some(gem.id));
            words.reasons([
                (!means.has_premium, "atelier.dismantle-premium"),
                (!means.can_change, "atelier.dismantle-zone"),
                (is_socketed, "atelier.dismantle-socketed"),
                (!is_socketed && is_worn, "atelier.dismantle-changes"),
                (gem.is_locked, "atelier.dismantle-locked"),
            ])
        });
        button(words.text("atelier.dismantle"), can, why)
    }

    /// The three places of a gem, with what each one takes to be drawn again.
    fn mods_told(&self, words: &Words, view: &View, means: &Means) -> Value {
        let gem = self.gem.and_then(|id| own_gem(&view.wheel, id));
        let told = (0..=mods::SUPREME).map(|place| {
            let own = gem.and_then(|gem| Some((gem, gem.mods().nth(place)?, prices::of_reshape(place)?)));
            let Some((gem, number, price)) = own else { return Value::map([("place", (place as f64).into())]) };
            let of = Mod::at(place, number);
            let grade = mods::grade(&view.wheel, number, of.is_supreme);
            let about = words.mod_about(of, grade);
            let lines: usize = about.lines().map(|line| line.chars().count().div_ceil(IN_LINE)).sum();
            let fragments = means.fragments_of(price);
            let few_gold = (means.gold < price.gold)
                .then(|| words.with("atelier.reshape-gold", &[("gold", words.amount(price.gold))]));
            let kind = words.text(if price.is_greater { "atelier.of-greater" } else { "atelier.of-lesser" });
            let few_fragments = (fragments < price.fragments).then(|| {
                let values = [("count", words.amount(price.fragments)), ("kind", kind.into())];
                words.with("atelier.reshape-fragments", &values)
            });
            let others = words.reasons([
                (!means.has_premium, "atelier.reshape-premium"),
                (!means.can_change, "atelier.reshape-zone"),
                (gem.is_locked, "atelier.reshape-locked"),
            ]);
            Value::map([
                ("place", (place as f64).into()),
                ("picture", of.picture(grade, about.clone(), true)),
                ("is-long", (lines > 3).into()),
                ("text", about.into()),
                ("act", format!("reshape-{place}").into()),
                ("gold", words.cost(price.gold, means.gold, RESHAPE_ROOM)),
                ("fragments", words.cost(price.fragments, fragments, RESHAPE_ROOM)),
                ("coin", if price.is_greater { "greater-fragments" } else { "lesser-fragments" }.into()),
                ("why", joined(few_gold.into_iter().chain(few_fragments).chain([others])).into()),
            ])
        });
        Value::List(told.collect())
    }
}

/// A button that is off also without a reason to tell.
fn button(text: String, can: bool, why: String) -> Value {
    Value::map([("text", text.into()), ("off", if can { "" } else { "off" }.into()), ("why", why.into())])
}

fn mods_of<'a>(gem: &'a WheelGem, view: &'a View) -> impl Iterator<Item = (Mod, u8)> + 'a {
    gem.mods().enumerate().map(|(place, number)| {
        let of = Mod::at(place, number);
        (of, mods::grade(&view.wheel, number, of.is_supreme))
    })
}

fn mod_pictures(words: &Words, view: &View, gem: &WheelGem) -> Vec<Value> {
    mods_of(gem, view).map(|(of, grade)| of.picture(grade, words.mod_about(of, grade), true)).collect()
}

fn reveals_told(words: &Words, view: &View, means: &Means, files: &Appearances) -> Value {
    let is_full = view.wheel.gems.len() >= MOST;
    let told = (0_u8..).zip(means.unrevealed).map(|(quality, amount)| {
        let id = unrevealed(view.wheel.vocation, quality);
        let gold = prices::of_reveal(quality.into());
        let few_gold = (means.gold < gold).then(|| words.with("atelier.reveal-gold", &[("gold", words.amount(gold))]));
        let others = [
            words.reasons([(amount == 0, "atelier.reveal-none")]),
            if is_full {
                words.with("atelier.reveal-most", &[("most", words.amount(MOST as u64))])
            } else {
                String::new()
            },
            words.reasons([(!means.has_premium, "atelier.reveal-premium"), (!means.can_change, "atelier.reveal-zone")]),
        ];
        let name = files.name(id);
        let values = [("name", name.into()), ("count", words.amount(amount))];
        Value::map([
            ("thing", thing(id)),
            ("name", name.into()),
            ("text", words.with("atelier.reveal-name", &values).into()),
            ("act", format!("reveal-{quality}").into()),
            ("gold", words.cost(gold, means.gold, REVEAL_ROOM)),
            ("why", joined(few_gold.into_iter().chain(others)).into()),
        ])
    });
    Value::List(told.collect())
}
