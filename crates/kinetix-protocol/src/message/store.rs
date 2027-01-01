// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The store: its pages, what is sold in them, what it asks before something is paid and what was paid.

use super::{Message, MessageProblem, Result};
use crate::bytes::Input;

/// The titles of the two pages that end in another way.
const HOME: &str = "Home";
const SEARCH: &str = "Search";

/// How something that is sold looks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreLook {
    /// The name of a picture that does not come with the game. Empty when there is none.
    Picture(String),
    Mount(u16),
    Outfit {
        look: u16,
        colors: [u8; 4],
    },
    Item(u16),
    /// Another one for each sex.
    Both {
        is_male: bool,
        male: u16,
        female: u16,
        colors: [u8; 4],
    },
}

/// What of the store is opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreTarget {
    Home,
    /// A page that the client knows by its number.
    KnownPage(u8),
    Page {
        name: String,
        group: String,
    },
    KnownOffer(u8),
    Offer(u32),
    Search(String),
}

/// What is opened, in which order, and from where the player came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreLink {
    pub target: StoreTarget,
    pub sorting: u8,
    pub from: u8,
}

/// One of the pages, in the list of them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoreSection {
    pub name: String,
    /// Whether something in it is new or costs less.
    pub mark: u8,
    /// The names of its pictures.
    pub icons: Vec<String>,
    /// The one that it belongs to. Empty for the ones that are always seen.
    pub inside: String,
}

/// What makes an offer different from the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StoreMark {
    #[default]
    None,
    New,
    Sale {
        /// Seconds since 1970.
        until: u32,
        usual_price: u32,
    },
    /// It will not be sold for long.
    Timed,
}

/// How many of a product come together, and for how much.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoreAmount {
    pub offer: u32,
    pub count: u16,
    pub price: u32,
    /// Shown with the coins that can change hands. Our server takes the others too.
    pub in_transferable: bool,
    /// Why it cannot be bought, by the places in the list of the page. `None` when it can.
    pub refusals: Option<Vec<u16>>,
    pub mark: StoreMark,
    pub takes_tokens: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreProduct {
    pub name: String,
    pub amounts: Vec<StoreAmount>,
    pub look: StoreLook,
    pub can_be_tried: bool,
    pub group: String,
    pub popularity: u16,
    /// Seconds since 1970. Zero when it is not new.
    pub new_until: u32,
    /// Something has to be answered before it is paid.
    pub asks: bool,
    pub contents: Vec<(String, StoreLook)>,
}

/// A large picture of the first page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreBanner {
    pub picture: String,
    pub opens: StoreLink,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum StoreEnd {
    #[default]
    Nothing,
    /// The first page: pictures that take turns, each for so many seconds.
    Home { banners: Vec<StoreBanner>, seconds: u8 },
    /// What a search found, and whether there was more than what is told.
    Search { has_more: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StorePage {
    pub title: String,
    /// The offer that was asked for, or zero.
    pub marked: u32,
    pub sorting: u8,
    pub groups: Vec<String>,
    pub group: String,
    /// Reasons that the offers point to.
    pub refusals: Vec<String>,
    pub products: Vec<StoreProduct>,
    pub end: StoreEnd,
}

/// What something that went wrong is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreTrouble {
    Purchase,
    Network,
    History,
    Transfer,
    Information,
}

/// A world that a character could go to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreWorld {
    pub name: String,
    // ASSUMED(15.40): what both mean is not known; the client shows them as they come.
    pub is_locked: bool,
    pub needs_premium: bool,
    pub rules: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreSibling {
    pub name: String,
    pub world: String,
    pub vocation: String,
    pub level: u16,
}

/// What has to be answered before something is paid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreQuestion {
    /// Another name for the character.
    Name,
    /// The worlds, and what the character would have to settle before: a red skull, a black one, a guild that it
    /// leads, a house and coins in the market.
    World { worlds: Vec<StoreWorld>, hindrances: [bool; 5] },
    /// The name and the sex of a hireling.
    Hireling,
    /// Which of the characters is the main one.
    Character(Vec<StoreSibling>),
    /// Only whether the player is sure.
    Sure(String),
}

/// Something that was paid or received.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoreLine {
    pub number: u32,
    /// Seconds since 1970.
    pub time: u32,
    /// 0 for what was bought, 1 for a gift and 2 for what was given back.
    pub mode: u8,
    pub amount: i32,
    pub currency: u8,
    pub text: String,
    pub has_details: bool,
}

/// Coins that were sold or bought in the market.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreDeal {
    Single {
        time: u32,
        text: String,
        character: String,
        coins: i32,
        price: u64,
        gold: i64,
    },
    /// An offer that others accepted little by little.
    InParts {
        character: String,
        coins: u32,
        sold: u32,
        standing: u32,
        price: u64,
        gold: u64,
        parts: Vec<StorePart>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorePart {
    pub time: u32,
    pub text: String,
    /// Gold, or coins.
    pub is_gold: bool,
    pub amount: i64,
}

/// What the server tells about the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreNews {
    Sections(Vec<StoreSection>),
    Page(StorePage),
    Description {
        offer: u32,
        text: String,
    },
    Trouble {
        about: StoreTrouble,
        text: String,
    },
    Bought(String),
    /// Whether the coins that are known are the ones of now.
    CoinsKnown(bool),
    /// What is seen on the button that opens the store.
    Button {
        has_sale: bool,
        has_new: bool,
    },
    /// What that button opens.
    ButtonOpens(StoreLink),
    Question {
        offer: u32,
        question: StoreQuestion,
    },
    /// The new name of a hireling is asked. Both numbers go back.
    HirelingName {
        offer: u32,
        hireling: u32,
    },
    History {
        page: u32,
        pages: u32,
        lines: Vec<StoreLine>,
    },
    Deal {
        line: u32,
        deal: StoreDeal,
    },
}

impl Input<'_> {
    fn four(&mut self) -> Result<[u8; 4]> {
        Ok([self.u8()?, self.u8()?, self.u8()?, self.u8()?])
    }

    fn signed(&mut self) -> Result<i64> {
        Ok(self.u64()?.cast_signed())
    }

    fn texts(&mut self, count: usize) -> Result<Vec<String>> {
        // Each one is read from what came, so a wrong number ends the message before it takes memory.
        let mut texts = Vec::new();
        for _ in 0..count {
            texts.push(self.text()?);
        }
        Ok(texts)
    }

    fn store_look(&mut self) -> Result<StoreLook> {
        Ok(match self.u8()? {
            0 => StoreLook::Picture(self.text()?),
            1 => StoreLook::Mount(self.u16()?),
            2 => StoreLook::Outfit { look: self.u16()?, colors: self.four()? },
            3 => StoreLook::Item(self.u16()?),
            4 => {
                let is_male = self.u8()? == 1;
                StoreLook::Both { is_male, male: self.u16()?, female: self.u16()?, colors: self.four()? }
            }
            value => return Err(MessageProblem::Value { what: "the look of a product", value: value.into() }),
        })
    }

    fn store_link(&mut self) -> Result<StoreLink> {
        let target = match self.u8()? {
            1 => StoreTarget::KnownPage(self.u8()?),
            2 => StoreTarget::Page { name: self.text()?, group: self.text()? },
            3 => StoreTarget::KnownOffer(self.u8()?),
            4 => StoreTarget::Offer(self.u32()?),
            5 => StoreTarget::Search(self.text()?),
            _ => StoreTarget::Home,
        };
        Ok(StoreLink { target, sorting: self.u8()?, from: self.u8()? })
    }

    fn store_amount(&mut self) -> Result<StoreAmount> {
        const TRANSFERABLE: u8 = 1;
        let (offer, count, price) = (self.u32()?, self.u16()?, self.u32()?);
        let in_transferable = self.u8()? == TRANSFERABLE;
        let refusals =
            if self.flag()? { Some((0..self.u8()?).map(|_| Ok(self.u16()?)).collect::<Result<_>>()?) } else { None };
        let mark = match self.u8()? {
            1 => StoreMark::New,
            2 => StoreMark::Sale { until: self.u32()?, usual_price: self.u32()? },
            3 => StoreMark::Timed,
            _ => StoreMark::None,
        };
        Ok(StoreAmount { offer, count, price, in_transferable, refusals, mark, takes_tokens: self.flag()? })
    }

    fn store_product(&mut self) -> Result<StoreProduct> {
        let name = self.text()?;
        let amounts = (0..self.u8()?).map(|_| self.store_amount()).collect::<Result<_>>()?;
        let look = self.store_look()?;
        let (can_be_tried, group) = (self.flag()?, self.text()?);
        let (popularity, new_until, asks) = (self.u16()?, self.u32()?, self.flag()?);
        let mut contents = Vec::new();
        for _ in 0..self.u16()? {
            contents.push((self.text()?, self.store_look()?));
        }
        Ok(StoreProduct { name, amounts, look, can_be_tried, group, popularity, new_until, asks, contents })
    }

    fn store_page(&mut self) -> Result<StorePage> {
        let (title, marked, sorting) = (self.text()?, self.u32()?, self.u8()?);
        let groups = self.u8()?;
        let (groups, group) = (self.texts(groups.into())?, self.text()?);
        let refusals = self.u16()?;
        let refusals = self.texts(refusals.into())?;
        let mut products = Vec::new();
        for _ in 0..self.u16()? {
            products.push(self.store_product()?);
        }
        // The official client also knows these two pages by their names.
        let end = match title.as_str() {
            HOME => {
                let banner = |input: &mut Self| {
                    let picture = input.text()?;
                    Ok(StoreBanner { picture, opens: input.store_link()? })
                };
                let banners = (0..self.u8()?).map(|_| banner(self)).collect::<Result<_>>()?;
                StoreEnd::Home { banners, seconds: self.u8()? }
            }
            SEARCH => StoreEnd::Search { has_more: self.flag()? },
            _ => StoreEnd::Nothing,
        };
        Ok(StorePage { title, marked, sorting, groups, group, refusals, products, end })
    }

    fn store_question(&mut self) -> Result<StoreQuestion> {
        Ok(match self.u8()? {
            1 => StoreQuestion::Name,
            2 => {
                // Whether it is an express one.
                self.flag()?;
                let world = |input: &mut Self| {
                    let (name, is_locked, needs_premium) = (input.text()?, input.flag()?, input.flag()?);
                    Ok(StoreWorld { name, is_locked, needs_premium, rules: input.u8()? })
                };
                let worlds = (0..self.u8()?).map(|_| world(self)).collect::<Result<_>>()?;
                let hindrances = [self.flag()?, self.flag()?, self.flag()?, self.flag()?, self.flag()?];
                StoreQuestion::World { worlds, hindrances }
            }
            3 => StoreQuestion::Hireling,
            4 => {
                let sibling = |input: &mut Self| {
                    let (name, world, vocation) = (input.text()?, input.text()?, input.text()?);
                    Ok(StoreSibling { name, world, vocation, level: input.u16()? })
                };
                StoreQuestion::Character((0..self.u8()?).map(|_| sibling(self)).collect::<Result<_>>()?)
            }
            6 => StoreQuestion::Sure(self.text()?),
            value => return Err(MessageProblem::Value { what: "the question of the store", value: value.into() }),
        })
    }

    fn store_line(&mut self) -> Result<StoreLine> {
        let (number, time, mode) = (self.u32()?, self.u32()?, self.u8()?);
        let (amount, currency) = (self.u32()?.cast_signed(), self.u8()?);
        Ok(StoreLine { number, time, mode, amount, currency, text: self.text()?, has_details: self.flag()? })
    }

    fn store_deal(&mut self) -> Result<StoreDeal> {
        const GOLD: u8 = 1;
        match self.u8()? {
            0 => {
                let (time, text, character) = (self.u32()?, self.text()?, self.text()?);
                let coins = self.u32()?.cast_signed();
                Ok(StoreDeal::Single { time, text, character, coins, price: self.u64()?, gold: self.signed()? })
            }
            1 => {
                let (character, coins) = (self.text()?, self.u32()?);
                let (sold, standing) = (self.u32()?, self.u32()?);
                let (price, gold) = (self.u64()?, self.u64()?);
                let mut parts = Vec::new();
                for _ in 0..self.u16()? {
                    let (time, text) = (self.u32()?, self.text()?);
                    parts.push(StorePart { time, text, is_gold: self.u8()? == GOLD, amount: self.signed()? });
                }
                Ok(StoreDeal::InParts { character, coins, sold, standing, price, gold, parts })
            }
            value => Err(MessageProblem::Value { what: "the kind of a deal", value: value.into() }),
        }
    }

    /// `None` when the message is not about the store.
    pub(super) fn store(&mut self, code: u8) -> Result<Option<Message>> {
        let news = match code {
            0x19 => StoreNews::Button { has_sale: self.flag()?, has_new: self.flag()? },
            0xA8 => StoreNews::ButtonOpens(self.store_link()?),
            0xCB => StoreNews::Deal { line: self.u32()?, deal: self.store_deal()? },
            0xDB => StoreNews::HirelingName { offer: self.u32()?, hireling: self.u32()? },
            0xE0 => {
                let about = match self.u8()? {
                    0 => StoreTrouble::Purchase,
                    2 => StoreTrouble::History,
                    3 => StoreTrouble::Transfer,
                    4 => StoreTrouble::Information,
                    _ => StoreTrouble::Network,
                };
                StoreNews::Trouble { about, text: self.text()? }
            }
            0xE1 => {
                let offer = self.u32()?;
                // ASSUMED(15.40): what it says is not known, and our server always says no.
                self.flag()?;
                StoreNews::Question { offer, question: self.store_question()? }
            }
            0xEA => StoreNews::Description { offer: self.u32()?, text: self.text()? },
            0xF2 => StoreNews::CoinsKnown(self.flag()?),
            0xFB => {
                let mut sections = Vec::new();
                for _ in 0..self.u16()? {
                    let (name, mark, icons) = (self.text()?, self.u8()?, self.u8()?);
                    let icons = self.texts(icons.into())?;
                    sections.push(StoreSection { name, mark, icons, inside: self.text()? });
                }
                StoreNews::Sections(sections)
            }
            0xFC => StoreNews::Page(self.store_page()?),
            0xFD => {
                let (page, pages) = (self.u32()?, self.u32()?);
                let lines = (0..self.u8()?).map(|_| self.store_line()).collect::<Result<_>>()?;
                StoreNews::History { page, pages, lines }
            }
            0xFE => {
                self.u8()?;
                StoreNews::Bought(self.text()?)
            }
            _ => return Ok(None),
        };
        Ok(Some(Message::Store(Box::new(news))))
    }
}
