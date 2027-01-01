// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character has for the forge, what the player chose of it, and what it costs. The server only knows of it
//! when something is done.

use kinetix_assets::Appearances;
use kinetix_protocol::{ForgePair, ForgePrices, ForgeRequest, ForgeStock, ForgeThing};

/// Of dust, for each work.
const FUSION_DUST: u64 = 100;
const CONVERGED_FUSION_DUST: u64 = 130;
const TRANSFER_DUST: u64 = 100;
const CONVERGED_TRANSFER_DUST: u64 = 160;
/// How often a fusion works, and how often with a core.
pub const LUCK: u32 = 50;
pub const MORE_LUCK: u32 = 65;
/// How often a tier is lost when it does not, and how often with a core.
pub const LOSS: u32 = 100;
pub const LESS_LOSS: u32 = 50;
/// What slivers are made of, and how many.
pub const SLIVERS_DUST: u64 = 60;
pub const SLIVERS: u32 = 3;
/// What a core is made of.
pub const CORE_SLIVERS: u64 = 50;
/// How many times the limit of dust can be raised.
const MOST_LEVEL: u8 = 225;

/// A thing and its tier.
pub type Tiered = (u16, u8);

/// What the character has to pay with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Means {
    pub gold: u64,
    pub dust: u64,
    pub slivers: u64,
    pub cores: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fusion {
    pub converges: bool,
    pub first: Option<Tiered>,
    pub second: Option<u16>,
    pub for_luck: bool,
    pub for_safety: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Transfer {
    pub converges: bool,
    pub from: Option<Tiered>,
    pub to: Option<u16>,
}

/// What something costs. Zero of what is not known yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cost {
    pub gold: u64,
    pub dust: u64,
    pub cores: u64,
}

#[derive(Default)]
pub struct Bench {
    pub prices: ForgePrices,
    /// Nothing when the player is not at the forge.
    pub stock: Option<ForgeStock>,
    pub fusion: Fusion,
    pub transfer: Transfer,
}

fn has(things: &[ForgeThing], (id, tier): Tiered) -> bool {
    things.iter().any(|thing| (thing.id, thing.tier) == (id, tier))
}

fn of_tier<T: Copy + Default>(prices: &[(u8, T)], tier: u8) -> T {
    prices.iter().find(|(own, _)| *own == tier).map(|(_, price)| *price).unwrap_or_default()
}

/// How much dust fits after the limit was raised so many times.
pub fn limit(level: u8) -> u64 {
    (u64::from(level) + 5) * 20
}

impl Bench {
    /// Starts over with what the character has now.
    pub fn restart(&mut self, stock: Option<ForgeStock>) {
        if let Some(stock) = &stock {
            self.prices.level = stock.level;
        }
        self.stock = stock;
        (self.fusion, self.transfer) = (Fusion::default(), Transfer::default());
    }

    /// What was chosen stays as long as it is still there.
    pub fn restock(&mut self, stock: ForgeStock) {
        let (fusion, transfer) = (self.fusion, self.transfer);
        self.restart(Some(stock));
        (self.fusion.converges, self.transfer.converges) = (fusion.converges, transfer.converges);
        let place = fusion.first.and_then(|first| place_of(&self.firsts(), first));
        if let Some(place) = place {
            self.choose_first(place);
            if let Some(second) = fusion.second.and_then(|second| place_of_type(&self.seconds(), second)) {
                self.choose_second(second);
            }
        }
        let place = transfer.from.and_then(|from| place_of(&self.givers(), from));
        if let Some(place) = place {
            self.choose_from(place);
            if let Some(to) = transfer.to.and_then(|to| place_of_type(&self.takers(), to)) {
                self.choose_to(to);
            }
        }
    }

    fn groups(&self) -> &[Vec<ForgeThing>] {
        let Some(stock) = &self.stock else { return &[] };
        if self.fusion.converges { &stock.converged_fusions } else { &stock.fusions }
    }

    fn pairs(&self) -> &[ForgePair] {
        let Some(stock) = &self.stock else { return &[] };
        if self.transfer.converges { &stock.converged_transfers } else { &stock.transfers }
    }

    /// Everything that can be fused.
    pub fn firsts(&self) -> Vec<ForgeThing> {
        self.groups().iter().flatten().copied().collect()
    }

    /// What can be used up with the one that was chosen. That one only counts when there is another of it.
    pub fn seconds(&self) -> Vec<ForgeThing> {
        let Some((id, tier)) = self.fusion.first else { return Vec::new() };
        let group = self.groups().iter().find(|group| has(group, (id, tier)));
        let others = group.into_iter().flatten().filter(|thing| thing.tier == tier);
        // ASSUMED(15.40): the one that is fused does not count among those that can be used up.
        let left = |thing: &ForgeThing| {
            let amount = if thing.id == id { thing.amount.saturating_sub(1) } else { thing.amount };
            (amount > 0).then_some(ForgeThing { amount, ..*thing })
        };
        others.filter_map(left).collect()
    }

    pub fn givers(&self) -> Vec<ForgeThing> {
        self.pairs().iter().flat_map(|pair| &pair.givers).copied().collect()
    }

    /// What can have the tier of the one that was chosen: nothing of its own type.
    pub fn takers(&self) -> Vec<ForgeThing> {
        let Some(from) = self.transfer.from else { return Vec::new() };
        let pair = self.pairs().iter().find(|pair| has(&pair.givers, from));
        pair.into_iter().flat_map(|pair| &pair.takers).filter(|taker| taker.id != from.0).copied().collect()
    }

    pub fn choose_first(&mut self, place: usize) {
        let Some(first) = self.firsts().get(place).copied() else { return };
        self.fusion.first = Some((first.id, first.tier));
        self.fusion.second = match &self.seconds()[..] {
            [only] if !self.fusion.converges => Some(only.id),
            _ => None,
        };
    }

    pub fn choose_second(&mut self, place: usize) {
        if let Some(second) = self.seconds().get(place) {
            self.fusion.second = Some(second.id);
        }
    }

    pub fn choose_from(&mut self, place: usize) {
        if let Some(from) = self.givers().get(place) {
            self.transfer = Transfer { from: Some((from.id, from.tier)), to: None, ..self.transfer };
        }
    }

    pub fn choose_to(&mut self, place: usize) {
        if let Some(to) = self.takers().get(place) {
            self.transfer.to = Some(to.id);
        }
    }

    pub fn converge_fusion(&mut self, converges: bool) {
        if self.fusion.converges != converges {
            self.fusion = Fusion { converges, ..Fusion::default() };
        }
    }

    pub fn converge_transfer(&mut self, converges: bool) {
        if self.transfer.converges != converges {
            self.transfer = Transfer { converges, ..Transfer::default() };
        }
    }

    /// A core is spent for more luck, or not any longer.
    pub fn turn_luck(&mut self, means: &Means) {
        if self.fusion.for_luck || self.can_have_luck(means) {
            self.fusion.for_luck = !self.fusion.for_luck;
        }
    }

    pub fn turn_safety(&mut self, means: &Means) {
        if self.fusion.for_safety || self.can_have_safety(means) {
            self.fusion.for_safety = !self.fusion.for_safety;
        }
    }

    /// A core that is used for one is not there for the other.
    pub fn can_have_luck(&self, means: &Means) -> bool {
        means.cores > u64::from(self.fusion.for_safety)
    }

    pub fn can_have_safety(&self, means: &Means) -> bool {
        means.cores > u64::from(self.fusion.for_luck)
    }

    fn gold_by_class(&self, id: u16, tier: u8, files: &Appearances) -> u64 {
        let class = files.trade(id).market.map_or(0, |market| market.class);
        let prices = self.prices.classes.iter().find(|(own, _)| *own == class);
        prices.map_or(0, |(_, prices)| of_tier(prices, tier))
    }

    pub fn fusion_cost(&self, files: &Appearances) -> Cost {
        let Fusion { converges, first, for_luck, for_safety, .. } = self.fusion;
        let gold = match first {
            Some((_, tier)) if converges => of_tier(&self.prices.converged_fusions, tier),
            Some((id, tier)) => self.gold_by_class(id, tier, files),
            None => 0,
        };
        let dust = if converges { CONVERGED_FUSION_DUST } else { FUSION_DUST };
        Cost { gold, dust, cores: u64::from(for_luck) + u64::from(for_safety) }
    }

    /// The tier that is received.
    pub fn given_tier(&self) -> u8 {
        let tier = self.transfer.from.map_or(0, |(_, tier)| tier);
        if self.transfer.converges { tier } else { tier.saturating_sub(1) }
    }

    pub fn transfer_cost(&self, files: &Appearances) -> Cost {
        let Transfer { converges, from, .. } = self.transfer;
        let (gold, cores) = match from {
            Some((_, tier)) if converges => (of_tier(&self.prices.converged_transfers, tier), self.given_tier()),
            Some((id, tier)) => (self.gold_by_class(id, tier.saturating_sub(1), files), self.given_tier()),
            None => (0, 0),
        };
        let cores = if from.is_some() { of_tier(&self.prices.cores, cores).into() } else { 0 };
        let dust = if converges { CONVERGED_TRANSFER_DUST } else { TRANSFER_DUST };
        Cost { gold, dust, cores }
    }

    /// What is missing makes it impossible, as a price that is not known.
    pub fn can_fuse(&self, means: &Means, files: &Appearances) -> bool {
        let cost = self.fusion_cost(files);
        self.fusion.second.is_some() && cost.gold > 0 && means.gold >= cost.gold && means.dust >= cost.dust
    }

    pub fn can_transfer(&self, means: &Means, files: &Appearances) -> bool {
        let cost = self.transfer_cost(files);
        let can_pay = cost.gold > 0 && means.gold >= cost.gold && means.dust >= cost.dust;
        self.transfer.to.is_some() && can_pay && cost.cores > 0 && means.cores >= cost.cores
    }

    /// Asks for the fusion that was chosen, and forgets it.
    pub fn fuse(&mut self, means: &Means, files: &Appearances) -> Option<ForgeRequest> {
        let can_be_done = self.can_fuse(means, files);
        let Fusion { converges, first, second, for_luck, for_safety } = self.fusion;
        let ((first, tier), second) = first.zip(second).filter(|_| can_be_done)?;
        self.fusion = Fusion { converges, ..Fusion::default() };
        Some(if converges {
            ForgeRequest::FuseByConvergence { first, tier, second }
        } else {
            ForgeRequest::Fuse { first, tier, second, for_luck, for_safety }
        })
    }

    pub fn transfer(&mut self, means: &Means, files: &Appearances) -> Option<ForgeRequest> {
        let can_be_done = self.can_transfer(means, files);
        let Transfer { converges, from, to } = self.transfer;
        let ((from, tier), to) = from.zip(to).filter(|_| can_be_done)?;
        self.transfer = Transfer { converges, ..Transfer::default() };
        Some(ForgeRequest::Transfer { converges, from, tier, to })
    }

    /// The dust that raises the limit once more. Nothing when it cannot be raised any longer.
    pub fn limit_cost(&self) -> Option<u64> {
        (self.prices.level < MOST_LEVEL).then(|| u64::from(self.prices.level) + 25)
    }
}

fn place_of(things: &[ForgeThing], (id, tier): Tiered) -> Option<usize> {
    things.iter().position(|thing| (thing.id, thing.tier) == (id, tier))
}

fn place_of_type(things: &[ForgeThing], id: u16) -> Option<usize> {
    things.iter().position(|thing| thing.id == id)
}
