// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The windows over the store: what is confirmed, asked and told. There is only one at a time.

use std::time::{Duration, Instant};

use kinetix_protocol::{
    StoreAnswer, StoreDeal, StorePage, StoreQuestion, StoreRequest, StoreSibling, StoreTrouble, StoreWorld,
};
use kinetix_ui::Value;

use super::shelf::{Purse, Sight};
use super::{CHOICE, DATA, chosen, past, put, take_text, today};
use crate::stage::Stage;

const WINDOWS: [&str; 5] = ["store-payment", "store-question", "store-message", "store-gift", "store-deal"];
/// The large button of a purchase: it moves while it waits, and it ends when it is pressed.
const IDLE_FRAMES: u32 = 6;
const PRESSED_FRAMES: u32 = 13;
const SLOW: Duration = Duration::from_millis(150);
const FAST: Duration = Duration::from_millis(100);
/// From this one on they are faster.
/// Until when, in milliseconds, each picture of the dragon is seen.
const DRAGON: [(u128, u32); 6] = [(150, 1), (300, 2), (600, 3), (750, 4), (900, 5), (DRAGON_TURN, 6)];
const DRAGON_TURN: u128 = 3900;
const FIRST_FAST: u32 = IDLE_FRAMES + 7;
/// What a character has to settle before it goes to another world, in the order of the server.
const HINDRANCES: [&str; 5] = ["red-skull", "black-skull", "guild", "house", "market"];
const RULES: [&str; 5] = ["open", "optional", "hardcore", "retro-open", "retro-hardcore"];

#[derive(Default)]
pub struct Animation {
    frame: u32,
    began_at: Option<Instant>,
    next_at: Option<Instant>,
}

/// One of them, and whether its window was already opened.
pub struct Open {
    what: Dialog,
    is_shown: bool,
}

impl From<Dialog> for Open {
    fn from(what: Dialog) -> Self {
        Self { what, is_shown: false }
    }
}

impl Open {
    pub fn wake_at(&self) -> Option<Instant> {
        if let Dialog::Bought { animation, .. } = &self.what { animation.next_at } else { None }
    }
}

pub enum Dialog {
    Payment {
        offer: u32,
        with_tokens: bool,
    },
    Question {
        offer: u32,
        question: StoreQuestion,
    },
    HirelingName {
        offer: u32,
        hireling: u32,
    },
    Bought {
        text: String,
        animation: Animation,
    },
    Trouble {
        about: &'static str,
        text: String,
    },
    /// The search for these words found more than what is shown.
    TooMany(String),
    Gift,
    Deal(StoreDeal),
}

/// What the dialogs need to know.
pub struct Given<'a> {
    pub page: Option<&'a StorePage>,
    /// The ones that can be given.
    pub coins: u32,
    /// How many of them go together.
    pub pack: u32,
    pub now: Instant,
}

#[derive(Default)]
pub struct Answer {
    pub request: Option<StoreRequest>,
    pub pays_at_once: bool,
}

pub fn payment(offer: u32, with_tokens: bool) -> StoreRequest {
    StoreRequest::Buy { offer, with_tokens, answer: StoreAnswer::None }
}

pub fn close_all(stage: &mut Stage) {
    for window in WINDOWS {
        stage.close(window);
    }
}

impl Dialog {
    pub fn trouble(about: StoreTrouble, text: &str) -> Self {
        let about = match about {
            StoreTrouble::Purchase => "purchase",
            StoreTrouble::Network => "network",
            StoreTrouble::History => "history",
            StoreTrouble::Transfer => "transfer",
            StoreTrouble::Information => "information",
        };
        Self::Trouble { about, text: text.to_owned() }
    }

    fn window(&self) -> &'static str {
        match self {
            Self::Payment { .. } => "store-payment",
            Self::Question { .. } | Self::HirelingName { .. } => "store-question",
            Self::Bought { .. } | Self::Trouble { .. } | Self::TooMany(_) => "store-message",
            Self::Gift => "store-gift",
            Self::Deal(_) => "store-deal",
        }
    }

    /// What it shows from the beginning. Nothing when what it is about is gone.
    fn shown(&self, given: &Given<'_>, stage: &Stage) -> Option<Value> {
        let tr = |name: &str| stage.interface.translate(&format!("store.{name}"), &[]);
        Some(match self {
            Self::Payment { offer, with_tokens } => {
                let of =
                    |product: &&kinetix_protocol::StoreProduct| product.amounts.iter().any(|one| one.offer == *offer);
                let product = given.page?.products.iter().find(of)?;
                let amount = product.amounts.iter().find(|one| one.offer == *offer)?;
                // It was looked at before the window opened.
                let purse = Purse { coins: u32::MAX, transferable: u32::MAX, tokens: u64::MAX };
                let shows_male = match stage.text(&format!("{DATA}.product.sex")).as_str() {
                    "male" => Some(true),
                    "female" => Some(false),
                    _ => None,
                };
                Sight { purse, now: today(), shows_male, stage }.payment(product, amount, *with_tokens)
            }
            Self::Question { question, .. } => match question {
                StoreQuestion::Name => asks_name("name"),
                StoreQuestion::Hireling => Value::map([
                    ("kind", "hireling".into()),
                    ("is-explained", true.into()),
                    ("button", "blue".into()),
                    ("sexes", Value::List(vec!["male".into(), "female".into()])),
                ]),
                StoreQuestion::Sure(text) => Value::map([
                    ("kind", "sure".into()),
                    ("text", stage.interface.server_text(text).into()),
                    ("button", "blue".into()),
                ]),
                StoreQuestion::Character(siblings) => {
                    let row = |one: &StoreSibling| {
                        Value::map([
                            ("name", one.name.as_str().into()),
                            ("second", one.world.as_str().into()),
                            ("third", one.vocation.as_str().into()),
                            ("fourth", u32::from(one.level).into()),
                        ])
                    };
                    Value::map([
                        ("kind", "character".into()),
                        ("is-explained", siblings.is_empty().into()),
                        ("is-empty", siblings.is_empty().into()),
                        ("button", "blue".into()),
                        (
                            "rows",
                            if siblings.is_empty() {
                                Value::Nil
                            } else {
                                Value::List(siblings.iter().map(row).collect())
                            },
                        ),
                    ])
                }
                StoreQuestion::World { worlds, hindrances } => {
                    let row = |one: &StoreWorld| {
                        let rules = RULES.get(usize::from(one.rules)).map(|name| tr(&format!("rules.{name}")));
                        let locked = if one.is_locked { tr("world-locked") } else { String::new() };
                        let premium = if one.needs_premium { tr("world-premium") } else { String::new() };
                        Value::map([
                            ("name", one.name.as_str().into()),
                            ("second", rules.unwrap_or_default().into()),
                            ("third", premium.into()),
                            ("fourth", locked.into()),
                        ])
                    };
                    let held = HINDRANCES.iter().zip(hindrances).filter(|(_, is_there)| **is_there);
                    let held: Vec<Value> = held.map(|(name, _)| tr(&format!("hindrances.{name}")).into()).collect();
                    Value::map([
                        ("kind", "world".into()),
                        ("is-explained", true.into()),
                        ("button", "blue".into()),
                        ("is-held", (!held.is_empty()).into()),
                        ("held", if held.is_empty() { Value::Nil } else { Value::List(held) }),
                        ("rows", Value::List(worlds.iter().map(row).collect())),
                    ])
                }
            },
            Self::HirelingName { .. } => asks_name("hireling-name"),
            Self::Bought { text, animation } => Value::map([
                ("kind", "bought".into()),
                ("text", stage.interface.server_text(text).into()),
                ("frame", animation.frame.into()),
            ]),
            Self::Trouble { about, text } => {
                Value::map([("kind", (*about).into()), ("text", stage.interface.server_text(text).into())])
            }
            Self::TooMany(words) => {
                Value::map([("kind", "information".into()), ("text", too_many(words, stage).into())])
            }
            Self::Gift => {
                let packs = given.coins / given.pack;
                Value::map([("coins", given.coins.into()), ("packs", packs.into()), ("pack", given.pack.into())])
            }
            Self::Deal(deal) => past::deal(deal, stage),
        })
    }

    /// Why what is in the fields is not an answer yet.
    fn is_ready(&self, given: &Given<'_>, stage: &Stage) -> bool {
        let has = |name: &str| !chosen(stage, name).trim().is_empty();
        match self {
            Self::HirelingName { .. }
            | Self::Question { question: StoreQuestion::Name | StoreQuestion::Hireling, .. } => has("name"),
            Self::Question { question: StoreQuestion::Character(_), .. } => has("pick"),
            Self::Question { question: StoreQuestion::World { hindrances, .. }, .. } => {
                has("pick") && !hindrances.contains(&true)
            }
            Self::Gift => has("name") && given.coins >= given.pack,
            _ => true,
        }
    }

    fn answer(&self, given: &Given<'_>, stage: &Stage) -> Option<StoreRequest> {
        let name = chosen(stage, "name").trim().to_owned();
        let pick = chosen(stage, "pick");
        Some(match self {
            Self::Payment { offer, with_tokens } => payment(*offer, *with_tokens),
            Self::Question { offer, question } => {
                let answer = match question {
                    StoreQuestion::Name => StoreAnswer::Name(name),
                    StoreQuestion::World { .. } => StoreAnswer::World(pick),
                    StoreQuestion::Hireling => {
                        StoreAnswer::Hireling { name, is_male: chosen(stage, "hireling-sex") != "female" }
                    }
                    StoreQuestion::Character(_) => StoreAnswer::Character(pick),
                    StoreQuestion::Sure(_) => StoreAnswer::Sure,
                };
                StoreRequest::Buy { offer: *offer, with_tokens: false, answer }
            }
            Self::HirelingName { offer, hireling } => {
                StoreRequest::NameHireling { name, offer: *offer, hireling: *hireling }
            }
            Self::Gift => StoreRequest::GiveCoins { to: name, coins: packs(given, stage) * given.pack },
            Self::Bought { .. } | Self::Trouble { .. } | Self::TooMany(_) | Self::Deal(_) => return None,
        })
    }
}

fn too_many(words: &str, stage: &Stage) -> String {
    stage.interface.translate("store.too-many", &[("words", words.into())])
}

fn asks_name(kind: &str) -> Value {
    let parts = [("has-name", true.into()), ("is-explained", true.into()), ("button", "plain".into())];
    Value::map(parts.into_iter().chain([("kind", kind.into())]))
}

fn packs(given: &Given<'_>, stage: &Stage) -> u32 {
    let chosen = stage.number(&format!("{CHOICE}.packs")).unwrap_or_default().max(0.0) as u32;
    chosen.clamp(1, (given.coins / given.pack).max(1))
}

/// Opens the window of a new dialog, and does what the player answers in it.
pub fn follow(dialog: &mut Option<Open>, given: &Given<'_>, stage: &mut Stage) -> Answer {
    let mut answered = Answer::default();
    let asked = take_text(stage, "answer");
    let Some(Open { what: open, is_shown }) = dialog else { return answered };
    let path = format!("{DATA}.dialog");
    let window = open.window();
    if !std::mem::replace(is_shown, true) {
        close_all(stage);
        let Some(shown) = open.shown(given, stage) else {
            *dialog = None;
            return answered;
        };
        stage.change(&path, shown);
        let first = [
            ("name", "".into()),
            ("pick", "".into()),
            ("hireling-sex", "male".into()),
            ("packs", 1_u32.into()),
            ("at-once", false.into()),
        ];
        for (name, first) in first {
            put(stage, &format!("{CHOICE}.{name}"), first);
        }
        stage.open_window(window);
    } else if !stage.interface.is_open(window) {
        stage.change(&path, Value::Nil);
        *dialog = None;
        return answered;
    }
    put(stage, &format!("{path}.is-ready"), open.is_ready(given, stage).into());
    if let Dialog::Gift = open {
        put(stage, &format!("{path}.amount"), (packs(given, stage) * given.pack).into());
    }
    let is_done = if let Dialog::Bought { animation, .. } = open {
        let is_done = animation.go_on(given.now, asked.is_some());
        let is_pressed = animation.frame >= IDLE_FRAMES;
        put(stage, &format!("{path}.dragon"), animation.dragon(given.now).into());
        put(stage, &format!("{path}.is-pressed"), is_pressed.into());
        let first = if is_pressed { IDLE_FRAMES } else { 0 };
        put(stage, &format!("{path}.frame"), (animation.frame - first).into());
        is_done
    } else {
        asked.is_some() && open.is_ready(given, stage)
    };
    if is_done {
        answered.pays_at_once = matches!(open, Dialog::Payment { .. }) && stage.is_true(&format!("{CHOICE}.at-once"));
        answered.request = open.answer(given, stage);
        stage.close(window);
        stage.change(&path, Value::Nil);
        *dialog = None;
    }
    answered
}

impl Animation {
    /// The picture of the dragon over the window, which blinks from time to time.
    fn dragon(&mut self, now: Instant) -> u32 {
        let passed = now.duration_since(*self.began_at.get_or_insert(now)).as_millis() % DRAGON_TURN;
        DRAGON.iter().find(|(until, _)| passed < *until).map_or(0, |(_, picture)| *picture)
    }

    /// True when it ended.
    fn go_on(&mut self, now: Instant, is_pressed: bool) -> bool {
        if is_pressed && self.frame < IDLE_FRAMES {
            (self.frame, self.next_at) = (IDLE_FRAMES, Some(now + SLOW));
        }
        let Some(at) = self.next_at else {
            self.next_at = Some(now + SLOW);
            return false;
        };
        if now < at {
            return false;
        }
        self.frame += 1;
        if self.frame == IDLE_FRAMES {
            self.frame = 0;
        }
        self.next_at = Some(now + if self.frame < FIRST_FAST { SLOW } else { FAST });
        self.frame >= IDLE_FRAMES + PRESSED_FRAMES
    }
}
