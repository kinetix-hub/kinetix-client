// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the Cyclopedia tells of the character: a menu, and the page that was chosen in it.

mod achievements;
mod belongings;
mod bought;
mod defence;
mod history;
mod looks;
mod offence;
mod other;
mod stat;
mod strength;
mod titles;

use kinetix_protocol::{Account, Message, Order, Profile, ProfileBase, ProfilePage, Unseen};
use kinetix_ui::Value;

use super::{CHOICE, DATA, number, put, take};
use crate::account;
use crate::game::Game;
use crate::inspect::{Person, look};
use crate::stage::Stage;
use achievements::AchievementPage;
use belongings::BelongingPage;
use history::History;
use looks::LookPage;
use other::OtherPage;
use titles::TitlePage;

/// The character itself, whatever its number is.
const OWN: u32 = 0;
const GENERAL: &str = "general";
const OFFENCE: &str = "offence";
const DEFENCE: &str = "defence";
const MISC: &str = "misc";
const DEATHS: &str = "deaths";
const KILLS: &str = "kills";
const ACHIEVEMENTS: &str = "achievements";
const BELONGINGS: &str = "belongings";
const LOOKS: &str = "looks";
const BOUGHT: &str = "bought";
const TITLES: &str = "titles";
/// Opened by the character itself, and not by the menu.
const WORN: &str = "worn";
/// The parts of the menu, each with its pages. One without more pages is a page itself.
const MENU: [(&str, &[&str]); 7] = [
    ("stats", &[GENERAL, OFFENCE, DEFENCE, MISC]),
    ("battles", &[DEATHS, KILLS]),
    (ACHIEVEMENTS, &[]),
    (BELONGINGS, &[]),
    (LOOKS, &[]),
    (BOUGHT, &[]),
    (TITLES, &[]),
];

#[derive(Default)]
pub struct Character {
    /// Another player has fewer pages.
    player: u32,
    is_seen: bool,
    base: Option<ProfileBase>,
    page: &'static str,
    /// The page was asked for and did not come yet.
    awaited: Option<u8>,
    account: Option<Account>,
    general: Value,
    offence: Value,
    defence: Value,
    misc: OtherPage,
    deaths: History,
    kills: History,
    achievements: AchievementPage,
    belongings: BelongingPage,
    looks: LookPage,
    bought: Value,
    titles: TitlePage,
    worn: Option<Person>,
    /// What a page could not be shown for, to be said once.
    problem: Option<Unseen>,
    is_stale: bool,
}

impl Character {
    /// Of another player, from the first page on.
    pub fn of(player: u32, stage: &mut Stage) -> Self {
        stage.change(&format!("{CHOICE}.character-page"), GENERAL.into());
        Self { player, ..Self::default() }
    }

    pub fn hear(&mut self, message: &Message) {
        let Message::Profile(profile) = message else { return };
        // It may be of somebody whose pages are seen in another window.
        if !self.is_seen {
            return;
        }
        let number = match &**profile {
            Profile::Base(base) => {
                self.base = Some(base.clone());
                None
            }
            Profile::Account(account) => {
                self.account.clone_from(account);
                None
            }
            Profile::General(general) => {
                self.general = strength::numbers(general);
                Some(ProfilePage::General.number())
            }
            Profile::Offence(offence) => {
                self.offence = offence::numbers(offence);
                Some(ProfilePage::Offence.number())
            }
            Profile::Defence(defence) => {
                self.defence = defence::numbers(defence);
                Some(ProfilePage::Defence.number())
            }
            Profile::Miscellany(misc) => {
                self.misc.hear(misc);
                Some(ProfilePage::Miscellany.number())
            }
            Profile::Deaths(part) => {
                self.deaths.hear(part.page, part.pages, history::deaths(&part.lines));
                Some(ProfilePage::Deaths(1).number())
            }
            Profile::Kills(part) => {
                self.kills.hear(part.page, part.pages, history::kills(&part.lines));
                Some(ProfilePage::Kills(1).number())
            }
            Profile::Achievements(all) => {
                self.achievements.hear(all);
                Some(ProfilePage::Achievements.number())
            }
            Profile::Belongings(all) => {
                self.belongings.hear(all);
                Some(ProfilePage::Belongings.number())
            }
            Profile::Looks(all) => {
                self.looks.hear(all);
                Some(ProfilePage::Looks.number())
            }
            Profile::Bought(all) => {
                self.bought = bought::page(all);
                Some(ProfilePage::Bought.number())
            }
            Profile::Titles { shown, all } => {
                self.titles.hear(*shown, all);
                Some(ProfilePage::Titles.number())
            }
            Profile::Worn(worn) => {
                self.worn = Some(Person::new(worn));
                Some(ProfilePage::Worn.number())
            }
            Profile::Unseen { page, why } => {
                if self.awaited == Some(*page) {
                    self.problem = Some(*why);
                }
                Some(*page)
            }
        };
        if number.is_some() && self.awaited == number {
            self.awaited = None;
        }
        self.is_stale = true;
    }

    /// Returns what to ask the server for. The pages are asked for each time that they are seen.
    pub fn update(&mut self, is_seen: bool, game: &Game, stage: &mut Stage) -> Vec<Order> {
        let mut pages = Vec::new();
        let mut orders = Vec::new();
        let is_new = is_seen && !self.is_seen;
        self.is_seen = is_seen;
        if !is_seen {
            return Vec::new();
        }
        if is_new {
            pages.extend([ProfilePage::Base, ProfilePage::Account]);
        }
        let chosen = page_named(&stage.text(&format!("{CHOICE}.character-page")));
        if is_new || chosen != self.page {
            self.page = chosen;
            pages.push(self.ask(1));
        }
        if let Some(step) = take(stage, "character-turn").and_then(|step| step.number()) {
            let history = if self.page == KILLS { &self.kills } else { &self.deaths };
            let page = history.turned(step);
            pages.extend(page.filter(|_| self.awaited.is_none()).map(|page| self.turn(page)));
        }
        match self.page {
            ACHIEVEMENTS => self.achievements.update(&game.achievements, stage),
            BELONGINGS => self.belongings.update(&game.appearances, stage),
            LOOKS => self.looks.update(stage),
            MISC => self.misc.update(&game.appearances, stage),
            TITLES => orders = self.titles.update(stage),
            WORN => {
                if let Some(worn) = &mut self.worn {
                    self.is_stale |= worn.choose(&format!("{CHOICE}.worn"), true, stage);
                }
            }
            _ => {}
        }
        if std::mem::take(&mut self.is_stale) {
            self.show(game, stage);
        }
        if let Some(why) = self.problem.take() {
            account::fail(stage, problem(why));
        }
        orders.extend(pages.into_iter().map(|page| Order::Profile { player: self.player, page }));
        orders
    }

    fn ask(&mut self, part: u16) -> ProfilePage {
        let page = match self.page {
            DEATHS => ProfilePage::Deaths(part),
            KILLS => ProfilePage::Kills(part),
            ACHIEVEMENTS => ProfilePage::Achievements,
            BELONGINGS => ProfilePage::Belongings,
            LOOKS => ProfilePage::Looks,
            BOUGHT => ProfilePage::Bought,
            TITLES => ProfilePage::Titles,
            WORN => ProfilePage::Worn,
            OFFENCE => ProfilePage::Offence,
            DEFENCE => ProfilePage::Defence,
            MISC => ProfilePage::Miscellany,
            _ => ProfilePage::General,
        };
        self.awaited = Some(page.number());
        self.is_stale = true;
        page
    }

    /// The lines of before are seen until the others come.
    fn turn(&mut self, part: u16) -> ProfilePage {
        let history = if self.page == KILLS { &mut self.kills } else { &mut self.deaths };
        history.is_turning = true;
        self.ask(part)
    }

    fn show(&self, game: &Game, stage: &mut Stage) {
        let is_turning = self.deaths.is_turning || self.kills.is_turning;
        let mut shown = vec![
            ("page", self.page.into()),
            ("menu", self.menu()),
            ("is-known", self.base.is_some().into()),
            ("is-loading", (self.awaited.is_some() && !is_turning).into()),
            ("general", self.general.clone()),
            ("offence", self.offence.clone()),
            ("defence", self.defence.clone()),
            ("bought", self.bought.clone()),
            ("deaths", self.deaths.shown()),
            ("kills", self.kills.shown()),
            ("worn", self.worn.as_ref().map(|worn| worn.shown(&game.appearances)).unwrap_or_default()),
        ];
        if let Some(base) = &self.base {
            shown.extend([
                ("name", base.name.as_str().into()),
                ("title", server(&base.title)),
                ("level", number(base.level)),
                ("vocation", base.vocation.as_str().into()),
                ("look", look(&base.outfit)),
            ]);
        }
        if let Some(account) = &self.account {
            shown.push(("account", account_of(account)));
        }
        put(stage, &format!("{DATA}.character"), Value::map(shown));
    }

    fn menu(&self) -> Value {
        let is_told = |name: &str| self.player == OWN || ![BOUGHT, TITLES].contains(&name);
        let parts = MENU.into_iter().filter(|(name, _)| is_told(name)).map(|(name, pages)| {
            let has_more = !pages.is_empty();
            let is_open = name == self.page || pages.contains(&self.page);
            let inside = pages
                .iter()
                .map(|page| Value::map([("name", (*page).into()), ("is-chosen", (*page == self.page).into())]));
            Value::map([
                ("name", name.into()),
                // The name of a part shows its first page.
                ("to", pages.first().copied().unwrap_or(name).into()),
                ("is-chosen", (name == self.page).into()),
                ("is-closed", (has_more && !is_open).into()),
                ("inside", Value::List(if is_open { inside.collect() } else { Vec::new() })),
            ])
        });
        Value::List(parts.collect())
    }
}

fn page_named(name: &str) -> &'static str {
    let pages = MENU.into_iter().flat_map(|(name, pages)| pages.iter().copied().chain([name])).chain([WORN]);
    pages.into_iter().find(|known| *known == name).unwrap_or(GENERAL)
}

/// Nothing when there is no text.
fn server(text: &str) -> Value {
    if text.is_empty() { Value::Nil } else { text.into() }
}

fn account_of(account: &Account) -> Value {
    let badges = account
        .badges
        .iter()
        .map(|(number, name)| Value::map([("picture", format!("n{number}").into()), ("name", name.as_str().into())]));
    Value::map([
        ("is-online", account.is_online.into()),
        ("has-premium", account.has_premium.into()),
        ("loyalty", server(&account.loyalty)),
        ("badges", if account.badges.is_empty() { Value::Nil } else { Value::List(badges.collect()) }),
    ])
}

fn problem(why: Unseen) -> &'static str {
    match why {
        Unseen::NoData => "no-character-data",
        Unseen::NotAllowed => "hidden-character",
        Unseen::MayNotInspect => "no-inspection",
    }
}

/// What was chosen, or the first when nothing of these was.
fn chosen(stage: &mut Stage, path: &str, names: &[&'static str]) -> &'static str {
    let text = stage.text(path);
    names.iter().copied().find(|name| *name == text).unwrap_or_else(|| {
        let first = names.first().copied().unwrap_or_default();
        stage.change(path, first.into());
        first
    })
}
