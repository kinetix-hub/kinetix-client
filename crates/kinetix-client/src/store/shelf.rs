// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How the sections, the products and their prices are shown.

use std::cmp::Reverse;

use kinetix_protocol::{StoreAmount, StoreEnd, StoreLook, StoreMark, StorePage, StoreProduct, StoreSection};
use kinetix_ui::Value;

use super::{ORDERS, chosen, description, first_offer};
use crate::stage::Stage;

const HOUR: i64 = 3_600;
const DAY: i64 = 86_400;
/// The pictures of the products and the ones of the sections are in folders with the name of their size.
const LARGE: &str = "64/";
const SMALL: &str = "13/";
/// Both addons, as what is sold has them.
// ASSUMED(15.40): the server does not say it.
const ADDONS: u32 = 3;

/// What the account can pay with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Purse {
    /// Every coin.
    pub coins: u32,
    pub transferable: u32,
    pub tokens: u64,
}

impl Purse {
    pub fn shown(&self) -> Value {
        Value::map([
            ("coins", self.coins.into()),
            ("transferable", self.transferable.into()),
            ("tokens", Value::Number(self.tokens as f64)),
        ])
    }
}

fn mark_of(mark: StoreMark, now: i64) -> &'static str {
    match mark {
        StoreMark::New => "new",
        StoreMark::Sale { until, .. } if i64::from(until) > now => "sale",
        StoreMark::Timed => "timed",
        StoreMark::Sale { .. } | StoreMark::None => "",
    }
}

fn place_of_order(stage: &Stage) -> usize {
    let order = chosen(stage, "sorting");
    ORDERS.iter().position(|name| *name == order).unwrap_or_default()
}

/// The products of the group that is chosen, in the order that is chosen.
pub fn visible<'a>(page: &'a StorePage, stage: &Stage) -> Vec<&'a StoreProduct> {
    let all = page.products.iter().filter(|product| !product.amounts.is_empty());
    if matches!(page.end, StoreEnd::Home { .. }) {
        return all.collect();
    }
    let group = chosen(stage, "group");
    let mut seen: Vec<_> = all.filter(|product| group.is_empty() || product.group == group).collect();
    match place_of_order(stage) {
        1 => seen.sort_by_cached_key(|product| product.name.to_lowercase()),
        2 => seen.sort_by_key(|product| Reverse(product.new_until)),
        _ => seen.sort_by_key(|product| Reverse(product.popularity)),
    }
    seen
}

/// The product whose details are seen: the one that was chosen, or the first one.
pub fn looked_at<'a>(page: &'a StorePage, offer: u32, stage: &Stage) -> Option<&'a StoreProduct> {
    if matches!(page.end, StoreEnd::Home { .. }) {
        return None;
    }
    let seen = visible(page, stage);
    seen.iter().find(|product| first_offer(product) == offer).or_else(|| seen.first()).copied()
}

pub fn sections(all: &[StoreSection], page: Option<&StorePage>, stage: &Stage) -> Value {
    let title = page.map_or("", |page| page.title.as_str());
    let row = |section: &StoreSection, inside: Vec<Value>, is_open: bool| {
        let picture = section.icons.first().map_or_else(String::new, |icon| format!("{SMALL}{icon}"));
        Value::map([
            ("name", section.name.as_str().into()),
            ("text", stage.interface.server_text(&section.name).into()),
            ("icon", Value::map([("picture", picture.into())])),
            ("is-chosen", (section.name == title).into()),
            ("is-open", is_open.into()),
            ("has-more", all.iter().any(|one| one.inside == section.name).into()),
            ("inside", Value::List(inside)),
        ])
    };
    // The client has its own one.
    let outer = all.iter().filter(|section| section.inside.is_empty() && section.name != super::HOME);
    let shown = outer.map(|section| {
        let inside: Vec<_> = all.iter().filter(|one| one.inside == section.name).collect();
        let is_open = inside.iter().any(|one| one.name == title);
        let inside = if is_open { inside.iter().map(|one| row(one, Vec::new(), false)).collect() } else { Vec::new() };
        row(section, inside, is_open)
    });
    Value::List(shown.collect())
}

/// For an `<item>`.
fn look(look: &StoreLook, shows_male: Option<bool>) -> Value {
    let someone = |id: u16, colors: [u8; 4]| {
        let colors = colors.map(|color| u32::from(color).into()).to_vec();
        Value::map([("outfit", u32::from(id).into()), ("colors", Value::List(colors)), ("addons", ADDONS.into())])
    };
    match look {
        StoreLook::Picture(name) if name.is_empty() => Value::map([("picture", "".into())]),
        StoreLook::Picture(name) => Value::map([("picture", format!("{LARGE}{name}").into())]),
        StoreLook::Mount(id) => someone(*id, [0; 4]),
        StoreLook::Outfit { look, colors } => someone(*look, *colors),
        StoreLook::Item(id) => Value::map([("id", u32::from(*id).into()), ("amount", 1_u32.into())]),
        StoreLook::Both { is_male, male, female, colors } => {
            someone(if shows_male.unwrap_or(*is_male) { *male } else { *female }, *colors)
        }
    }
}

/// How the things of the store are seen now.
pub struct Sight<'a> {
    pub purse: Purse,
    /// Seconds since 1970.
    pub now: i64,
    pub shows_male: Option<bool>,
    pub stage: &'a Stage,
}

impl Sight<'_> {
    fn tr(&self, name: &str, values: &[(&str, Value)]) -> String {
        self.stage.interface.translate(&format!("store.{name}"), values)
    }

    /// How much it costs less, and until when.
    fn sale(&self, amount: &StoreAmount) -> Option<(u32, String)> {
        let StoreMark::Sale { until, usual_price } = amount.mark else { return None };
        let left = i64::from(until) - self.now;
        if left <= 0 || usual_price == 0 {
            return None;
        }
        let less = 100 - (f64::from(amount.price) * 100.0 / f64::from(usual_price)).round().min(100.0) as u32;
        let (name, number) = match left {
            DAY.. => ("days-left", left / DAY),
            HOUR.. => ("hours-left", left / HOUR),
            _ => ("minutes-left", 0),
        };
        let left = self.tr(name, &[("count", Value::Number(number as f64))]);
        Some((usual_price, self.tr("sale-of", &[("percent", less.into()), ("left", left.into())])))
    }

    /// For `<store-price>`.
    pub fn price(&self, amount: &StoreAmount, with_tokens: bool) -> Value {
        let sale = self.sale(amount).filter(|_| !with_tokens);
        let coin = match (with_tokens, amount.in_transferable) {
            (true, _) => "cosmetic-token",
            (false, true) => "transferable",
            (false, false) => "tibia-coin",
        };
        let (usual, hint) = sale.map_or((Value::Nil, String::new()), |(usual, hint)| (usual.into(), hint));
        Value::map([
            ("amount", amount.price.into()),
            ("is-free", (amount.price == 0).into()),
            ("usual", usual),
            ("coin", coin.into()),
            ("short", self.is_short(amount, with_tokens).into()),
            ("hint", hint.into()),
        ])
    }

    fn is_short(&self, amount: &StoreAmount, with_tokens: bool) -> bool {
        let has = if with_tokens { self.purse.tokens } else { self.purse.coins.into() };
        has < u64::from(amount.price)
    }

    pub fn card(&self, product: &StoreProduct, is_chosen: bool) -> Value {
        let has_many = product.amounts.len() > 1;
        let amounts = product.amounts.iter().map(|amount| {
            let count = if has_many || amount.count > 1 { format!("{}x", amount.count) } else { String::new() };
            let mark = mark_of(amount.mark, self.now);
            Value::map([("count", count.into()), ("mark", mark.into()), ("price", self.price(amount, false))])
        });
        let marked = product.amounts.iter().find(|amount| !mark_of(amount.mark, self.now).is_empty());
        let hint = marked.and_then(|amount| self.sale(amount)).map(|(_, hint)| hint);
        let can_be_bought = product.amounts.iter().any(|amount| amount.refusals.is_none());
        Value::map([
            ("offer", first_offer(product).into()),
            ("name", product.name.as_str().into()),
            ("look", look(&product.look, None)),
            ("mark", marked.map_or("", |amount| mark_of(amount.mark, self.now)).into()),
            ("hint", hint.unwrap_or_default().into()),
            ("amounts", Value::List(amounts.collect())),
            ("is-blocked", (!can_be_bought).into()),
            ("is-chosen", is_chosen.into()),
        ])
    }

    /// Why an offer cannot be bought now. Empty when it can.
    fn why_not(&self, amount: &StoreAmount, page: &StorePage, with_tokens: bool) -> String {
        let reasons: Vec<String> = if let Some(refusals) = &amount.refusals {
            let known = refusals.iter().filter_map(|place| page.refusals.get(usize::from(*place)));
            known.map(|text| self.stage.interface.server_text(text)).collect()
        } else if self.is_short(amount, with_tokens) {
            vec![self.tr(
                match (with_tokens, amount.in_transferable) {
                    (true, _) => "few-tokens",
                    (false, true) => "few-transferable",
                    (false, false) => "few-coins",
                },
                &[],
            )]
        } else {
            return String::new();
        };
        let lines = reasons.iter().map(|reason| format!("• {reason}"));
        std::iter::once(self.tr("not-available", &[])).chain(lines).collect::<Vec<_>>().join("\n")
    }

    fn button(&self, product: &StoreProduct, amount: &StoreAmount, page: &StorePage, with_tokens: bool) -> Value {
        let text = if product.asks && !with_tokens {
            self.tr("configure", &[])
        } else if product.amounts.len() > 1 || (amount.count > 1 && !with_tokens) {
            self.tr("buy-many", &[("count", u32::from(amount.count).into())])
        } else {
            self.tr("buy", &[])
        };
        let why = self.why_not(amount, page, with_tokens);
        Value::map([
            ("offer", amount.offer.into()),
            ("text", text.into()),
            ("is-blocked", (!why.is_empty()).into()),
            ("why", why.into()),
            ("price", self.price(amount, with_tokens)),
        ])
    }

    /// Everything of the product that is looked at.
    pub fn product(&self, product: &StoreProduct, page: &StorePage, description: &str) -> Value {
        let buttons = |with_tokens: bool| {
            let amounts = product.amounts.iter().filter(|amount| !with_tokens || amount.takes_tokens);
            Value::List(amounts.map(|amount| self.button(product, amount, page, with_tokens)).collect())
        };
        let refused = product.amounts.iter().filter(|amount| amount.refusals.is_some()).count();
        let note = match refused {
            0 => String::new(),
            some => {
                let name = if some == product.amounts.len() { "all-blocked" } else { "some-blocked" };
                let button = self.tr(if product.asks { "configure" } else { "buy" }, &[]);
                self.tr(name, &[("button", button.into())])
            }
        };
        let contents = product.contents.iter().map(|(name, inside)| {
            Value::map([("name", name.as_str().into()), ("look", look(inside, self.shows_male))])
        });
        let sex = match &product.look {
            StoreLook::Both { is_male, .. } if self.shows_male.unwrap_or(*is_male) => "male",
            StoreLook::Both { .. } => "female",
            _ => "",
        };
        Value::map([
            ("name", product.name.as_str().into()),
            ("look", look(&product.look, self.shows_male)),
            ("sex", sex.into()),
            ("buttons", buttons(false)),
            (
                "token-buttons",
                if product.amounts.iter().any(|one| one.takes_tokens) { buttons(true) } else { Value::Nil },
            ),
            ("can-be-tried", product.can_be_tried.into()),
            ("note", note.into()),
            ("lines", description::shown(description, self.stage)),
            ("contents", if product.contents.is_empty() { Value::Nil } else { Value::List(contents.collect()) }),
        ])
    }

    /// What is confirmed before it is paid.
    pub fn payment(&self, product: &StoreProduct, amount: &StoreAmount, with_tokens: bool) -> Value {
        let has_many = product.amounts.len() > 1 || amount.count > 1;
        let name = if has_many { format!("{}x {}", amount.count, product.name) } else { product.name.clone() };
        Value::map([
            ("name", name.into()),
            ("look", look(&product.look, self.shows_male)),
            ("mark", mark_of(amount.mark, self.now).into()),
            ("price", self.price(amount, with_tokens)),
        ])
    }
}
