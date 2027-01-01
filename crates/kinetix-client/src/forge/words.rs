// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is explained below while the pointer is over a part of the forge.

use kinetix_assets::Appearances;
use kinetix_ui::Interface;

use super::bench::{self, Bench, LESS_LOSS, LUCK, MORE_LUCK, Means};

/// The parts of each page. What is inside of another one comes before it.
const FUSION: [&str; 7] = ["converge", "pick", "second", "dust", "luck", "safety", "act"];
const TRANSFER: [&str; 7] = ["converge", "from", "to", "giver", "dust", "cores", "act"];
const CONVERSION: [&str; 6] = ["slivers-act", "core-act", "limit-act", "slivers", "core", "limit"];

/// The name of the part under the pointer.
pub fn pointed(page: &str, interface: &Interface) -> Option<&'static str> {
    let parts: &[&str] = match page {
        "fusion" => &FUSION,
        "transfer" => &TRANSFER,
        "conversion" => &CONVERSION,
        _ => &[],
    };
    parts.iter().copied().find(|part| interface.is_pointed(&format!("#forge .over-{part}")))
}

pub struct Words<'a> {
    pub bench: &'a Bench,
    pub means: &'a Means,
    pub files: &'a Appearances,
    pub interface: &'a Interface,
}

impl Words<'_> {
    pub fn of(&self, page: &str, part: &str) -> String {
        match page {
            "fusion" => self.fusion(part),
            "transfer" => self.transfer(part),
            _ => self.conversion(part),
        }
    }

    fn tell(&self, key: &str, values: &[(&str, kinetix_ui::Value)]) -> String {
        self.interface.translate(&format!("forge.words.{key}"), values)
    }

    fn is_here(&self) -> bool {
        self.bench.stock.is_some()
    }

    /// Away from the forge some parts only say where it is done, and others say it besides.
    fn here(&self, work: &str, words: String) -> String {
        if self.is_here() { words } else { self.tell(&format!("visit-{work}"), &[]) }
    }

    fn anywhere(&self, work: &str, words: String) -> String {
        if self.is_here() { words } else { format!("{words}\n{}", self.tell(&format!("visit-{work}"), &[])) }
    }

    fn act(&self, work: &str, has_all: bool, can_be_done: bool) -> String {
        let key = match (self.is_here(), has_all, can_be_done) {
            (false, ..) => "visit".to_owned(),
            (true, false, _) => format!("{work}-choose"),
            (true, true, false) => "missing".to_owned(),
            (true, true, true) => format!("{work}-act"),
        };
        self.tell(&key, &[])
    }

    fn dust(&self, work: &str, price: u64) -> String {
        let how = if self.means.dust < price { "no-dust" } else { "dust" };
        let words = self.tell(&format!("{work}-{how}"), &[("price", (price as u32).into())]);
        self.anywhere(work, words)
    }

    fn fusion(&self, part: &str) -> String {
        let (bench, chosen) = (self.bench, self.bench.fusion);
        let has_none = bench.firsts().is_empty();
        let rates = [("usual", LUCK.into()), ("better", MORE_LUCK.into())];
        match part {
            "converge" => self.here("fusion", self.tell("fusion-converge", &[])),
            "pick" => self.here("fusion", self.tell(if has_none { "fusion-none" } else { "fusion-pick" }, &[])),
            "second" => {
                let key = match (chosen.second, chosen.first) {
                    (Some(_), Some((_, 0))) => "second-lost",
                    (Some(_), _) => "second-lower",
                    (None, _) if has_none => "fusion-none",
                    (None, _) => "pick-above",
                };
                self.here("fusion", self.tell(key, &[]))
            }
            "dust" => self.dust("fusion", bench.fusion_cost(self.files).dust),
            "luck" => {
                let key = if chosen.for_luck { "less-luck" } else { "more-luck" };
                self.anywhere("fusion", self.tell(key, &rates))
            }
            "safety" => {
                let key = if chosen.for_safety { "less-safety" } else { "more-safety" };
                self.anywhere("fusion", self.tell(key, &[("rate", LESS_LOSS.into())]))
            }
            _ => self.act("fusion", chosen.second.is_some(), bench.can_fuse(self.means, self.files)),
        }
    }

    fn transfer(&self, part: &str) -> String {
        let (bench, chosen) = (self.bench, self.bench.transfer);
        let has_none = bench.givers().is_empty();
        let cost = bench.transfer_cost(self.files);
        let pick = if has_none { "from-none" } else { "pick-above" };
        match part {
            "converge" => self.here("transfer", self.tell("transfer-converge", &[])),
            "from" => self.here("transfer", self.tell(if has_none { "from-none" } else { "from" }, &[])),
            "to" => {
                let key = match chosen.from {
                    None => "to-first",
                    Some(_) if bench.takers().is_empty() => "to-none",
                    Some(_) => "to",
                };
                self.here("transfer", self.tell(key, &[]))
            }
            "giver" => {
                let words = chosen.from.map_or_else(
                    || self.tell(pick, &[]),
                    |(id, tier)| {
                        let name = self.files.name(id).into();
                        self.tell("giver", &[("name", name), ("tier", u32::from(tier).into())])
                    },
                );
                self.here("transfer", words)
            }
            "dust" => self.dust("transfer", cost.dust),
            "cores" => {
                let key = match (chosen.from, cost.cores > 1, self.means.cores < cost.cores) {
                    (None, ..) => pick,
                    (Some(_), false, false) => "core",
                    (Some(_), false, true) => "no-core",
                    (Some(_), true, false) => "cores",
                    (Some(_), true, true) => "no-cores",
                };
                self.here("transfer", self.tell(key, &[("amount", (cost.cores as u32).into())]))
            }
            _ => self.act("transfer", chosen.to.is_some(), bench.can_transfer(self.means, self.files)),
        }
    }

    /// Works everywhere.
    fn conversion(&self, part: &str) -> String {
        let number = |number: u64| kinetix_ui::Value::from(number as u32);
        let level = self.bench.prices.level;
        let (now, next) = (bench::limit(level), bench::limit(level.saturating_add(1)));
        let cost = self.bench.limit_cost();
        let values = match part {
            "slivers-act" => vec![("price", number(bench::SLIVERS_DUST)), ("made", bench::SLIVERS.into())],
            "core-act" => vec![("price", number(bench::CORE_SLIVERS))],
            "limit-act" => {
                vec![("price", number(cost.unwrap_or_default())), ("now", number(now)), ("next", number(next))]
            }
            _ => vec![("now", number(now))],
        };
        let is_short = match part {
            "slivers-act" => self.means.dust < bench::SLIVERS_DUST,
            "core-act" => self.means.slivers < bench::CORE_SLIVERS,
            "limit-act" => cost.is_some_and(|cost| self.means.dust < cost),
            _ => false,
        };
        match (part, cost) {
            ("limit-act", None) => self.tell("limit-most", &[]),
            _ if is_short => self.tell(&format!("{part}-short"), &[]),
            ("core", _) => self.tell("make-core", &[]),
            _ => self.tell(part, &values),
        }
    }
}
