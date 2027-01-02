// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Social window: the friends of the account, the invitations, the accounts of others, the badges and who sees what.

mod pages;
mod teams;
#[cfg(test)]
mod tests;

use kinetix_protocol::{
    Badge, Blocked, FoundAccount, Friend, FriendNews, FriendRequest, Invitation, Message, Openness, Order,
};
use kinetix_ui::Value;

use crate::account;
use crate::cyclopedia::{self, Character};
use crate::game::Game;
use crate::stage::Stage;
use teams::Teams;

pub const WINDOW: &str = "social";
/// Where the chosen page is, which a key may choose too.
pub const TAB: &str = "social-choice.tab";
const QUESTION: &str = "friend-question";
/// What is shown.
const DATA: &str = "social";
/// What the player chose or pressed.
const CHOICE: &str = "social-choice";
/// The boxes that the player marks.
const MARKS: &str = "social-marks";
/// The button of the window shines: something happened that the player did not see yet.
const SHINES: &str = "social.shines";
pub const FRIENDS: &str = "friends";
pub const INVITATIONS: &str = "invitations";
pub const SEARCH: &str = "search";
pub const BADGES: &str = "badges";
pub const RULES: &str = "rules";
const TABS: [&str; 7] = [teams::JOIN, teams::ASSEMBLE, FRIENDS, INVITATIONS, SEARCH, BADGES, RULES];
/// Shorter names are not searched for, as in the official client.
const SHORTEST: usize = 2;

/// What is seen of the account that was searched for.
#[derive(Default)]
enum Search {
    #[default]
    Nothing,
    Waiting,
    NobodyFound,
    Found {
        account: Box<FoundAccount>,
        /// It was invited or blocked already.
        is_done: bool,
    },
}

#[derive(Default)]
pub struct Social {
    is_open: bool,
    teams: Teams,
    tab: String,
    friends: Vec<Friend>,
    invitations: Vec<Invitation>,
    blocked: Vec<Blocked>,
    badges: Vec<Badge>,
    rules: Vec<Openness>,
    search: Search,
    /// Whose pages are seen in the place of the account.
    visited: Option<Box<Character>>,
    /// Who the player was asked about, to be no longer a friend.
    asked: Option<u32>,
    /// What went wrong, to be said once.
    problem: Option<Problem>,
    shines: bool,
    is_stale: bool,
    /// What the lists are made for.
    filters: String,
    language: String,
}

enum Problem {
    NoMainCharacter,
    Told(String),
}

fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    stage.take(&format!("{CHOICE}.{name}"))
}

/// The name that is searched for.
fn written(stage: &Stage) -> String {
    stage.text(&format!("{CHOICE}.name")).trim().to_owned()
}

impl Social {
    pub fn hear(&mut self, message: &Message) {
        self.teams.hear(message);
        if let Some(visited) = &mut self.visited {
            visited.hear(message);
        }
        let Message::Friends(news) = message else { return };
        match &**news {
            FriendNews::NoMainCharacter => self.problem = Some(Problem::NoMainCharacter),
            FriendNews::Refused(why) => {
                self.problem = Some(Problem::Told(why.clone()));
                if let Search::Found { is_done, .. } = &mut self.search {
                    *is_done = false;
                } else {
                    self.search = Search::Nothing;
                }
            }
            FriendNews::NobodyFound => self.search = Search::NobodyFound,
            FriendNews::Invited | FriendNews::Befriended => self.shines = true,
            FriendNews::Friends(friends) => {
                self.friends.clone_from(friends);
                self.friends.sort_by_cached_key(|friend| friend.name.to_lowercase());
            }
            FriendNews::Invitations(invitations) => self.invitations.clone_from(invitations),
            FriendNews::Blocked(blocked) => self.blocked.clone_from(blocked),
            FriendNews::Account(account) => {
                self.search = Search::Found { account: Box::new(account.clone()), is_done: false };
            }
            FriendNews::Badges(badges) => self.badges.clone_from(badges),
            FriendNews::Rules(rules) => {
                self.rules.clone_from(rules);
                self.rules.sort_by_key(|rule| std::cmp::Reverse(rule.group));
            }
        }
        self.is_stale = true;
    }

    pub fn close(&mut self, stage: &mut Stage) {
        self.teams.leave(stage);
        *self = Self::default();
        leave(stage);
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, game: &Game, stage: &mut Stage) -> Vec<Order> {
        let is_open = stage.interface.is_open(WINDOW);
        if is_open != self.is_open {
            if !is_open {
                let (shines, mut teams) = (self.shines, std::mem::take(&mut self.teams));
                teams.leave(stage);
                self.close(stage);
                (self.shines, self.teams) = (shines, teams);
            }
            self.is_open = is_open;
            if is_open {
                self.begin(stage);
            }
        }
        if !is_open {
            if stage.is_true(SHINES) != self.shines {
                stage.change(SHINES, self.shines.into());
            }
            return Vec::new();
        }
        self.shines = false;
        // Before a new one is looked at: closing the Cyclopedia takes away what was at the same place.
        let orders = self.visited.as_mut().map(|visited| visited.update(true, game, stage));
        let filters = pages::filters(stage);
        if filters != self.filters {
            (self.filters, self.is_stale) = (filters, true);
            stage.change(&format!("{CHOICE}.chosen"), Value::Nil);
        }
        let can_search = !matches!(self.search, Search::Waiting) && written(stage).chars().count() >= SHORTEST;
        if can_search != stage.is_true(&format!("{DATA}.can-search")) {
            stage.change(&format!("{DATA}.can-search"), can_search.into());
        }
        let mut requests = self.turn_to(stage);
        requests.extend(self.obey(stage));
        requests.extend(self.follow_boxes(stage));
        if let Some(problem) = self.problem.take() {
            let why = match problem {
                Problem::NoMainCharacter => stage.interface.translate("social.no-main-character", &[]),
                Problem::Told(why) => why,
            };
            account::fail_with(stage, &why);
        }
        if self.language != stage.interface.language() {
            (self.language, self.is_stale) = (stage.interface.language().to_owned(), true);
        }
        if std::mem::take(&mut self.is_stale) {
            pages::show(self, stage);
        }
        let teams = self.teams.update(&self.tab, game, stage).into_iter().map(Order::Teams);
        requests.into_iter().map(Order::Friends).chain(teams).chain(orders.unwrap_or_default()).collect()
    }

    fn begin(&mut self, stage: &mut Stage) {
        let tab = stage.text(TAB);
        // ASSUMED(15.40): which page the official client begins with.
        let tab = TABS.into_iter().find(|known| *known == tab).unwrap_or(FRIENDS);
        let choice = [
            ("tab", tab.into()),
            ("group", "all".into()),
            ("list", "received".into()),
            ("badges", "all".into()),
            ("name", "".into()),
        ];
        stage.change(CHOICE, Value::map(choice));
        self.is_stale = true;
    }

    /// Each page is asked for when it is seen.
    fn turn_to(&mut self, stage: &mut Stage) -> Vec<FriendRequest> {
        if let Some(name) = take(stage, "account") {
            stage.change(TAB, SEARCH.into());
            (self.tab, self.visited, self.search) = (SEARCH.to_owned(), None, Search::Waiting);
            self.is_stale = true;
            return vec![FriendRequest::Search(name.to_string())];
        }
        let tab = stage.text(TAB);
        if tab == self.tab {
            return Vec::new();
        }
        (self.tab, self.visited, self.is_stale) = (tab, None, true);
        stage.change(&format!("{CHOICE}.chosen"), Value::Nil);
        match self.tab.as_str() {
            FRIENDS => vec![FriendRequest::Friends],
            INVITATIONS => vec![FriendRequest::Invitations, FriendRequest::Blocked],
            BADGES => vec![FriendRequest::Badges],
            RULES => vec![FriendRequest::Rules],
            _ => Vec::new(),
        }
    }

    fn obey(&mut self, stage: &mut Stage) -> Option<FriendRequest> {
        if take(stage, "find").is_some() {
            let name = written(stage);
            if stage.is_true(&format!("{DATA}.can-search")) {
                (self.search, self.is_stale) = (Search::Waiting, true);
                return Some(FriendRequest::Search(name));
            }
        }
        if let Some(visited) = take(stage, "visit").and_then(|number| number.number()) {
            // Both would show their character at the same place.
            stage.close(cyclopedia::WINDOW);
            (self.visited, self.is_stale) = (Some(Box::new(Character::of(visited as u32, stage))), true);
        }
        let is_hidden = self.visited.is_some() && stage.interface.is_open(cyclopedia::WINDOW);
        if take(stage, "back").is_some() || is_hidden {
            (self.visited, self.is_stale) = (None, true);
        }
        let (invites, blocks) = (take(stage, "invite").is_some(), take(stage, "block").is_some());
        if let Search::Found { account, is_done } = &mut self.search
            && (invites || blocks)
            && !*is_done
        {
            (*is_done, self.is_stale) = (true, true);
            let account = account.account;
            return Some(if invites { FriendRequest::Invite(account) } else { FriendRequest::Block(account) });
        }
        let agrees = take(stage, "agreed").is_some();
        if !stage.interface.is_open(QUESTION) {
            self.asked = None;
        } else if agrees {
            stage.close(QUESTION);
            let account = self.asked.take()?;
            self.friends.retain(|friend| friend.account != account);
            self.is_stale = true;
            return Some(FriendRequest::Unfriend(account));
        }
        self.answer(&take(stage, "ask")?, stage)
    }

    /// What was chosen in the menu of somebody.
    fn answer(&mut self, ask: &Value, stage: &mut Stage) -> Option<FriendRequest> {
        let number = |name| ask.get(name).and_then(Value::number);
        let account = number("account")? as u32;
        let group = number("group").map_or(0, |group| group as u8);
        Some(match ask.get("what")?.to_string().as_str() {
            "accept" => FriendRequest::Accept { account, group },
            "decline" => FriendRequest::Decline(account),
            "cancel" => FriendRequest::Cancel(account),
            "block" => FriendRequest::Block(account),
            "unblock" => FriendRequest::Unblock(account),
            "regroup" => FriendRequest::Regroup { account, group },
            "unfriend" => {
                let friend = self.friends.iter().find(|friend| friend.account == account)?;
                stage.change("friend-question.name", friend.name.as_str().into());
                stage.open_window(QUESTION);
                self.asked = Some(account);
                return None;
            }
            _ => return None,
        })
    }

    /// The boxes that the player marks are the lists of the pages themselves.
    fn follow_boxes(&mut self, stage: &mut Stage) -> Vec<FriendRequest> {
        if self.is_stale {
            return Vec::new();
        }
        let mut requests = Vec::new();
        if self.tab == BADGES {
            for (number, is_shown) in pages::marked_badges(stage) {
                let Some(badge) = self.badges.iter_mut().find(|badge| badge.number == number) else { continue };
                if badge.is_shown != is_shown {
                    (badge.is_shown, self.is_stale) = (is_shown, true);
                    requests.push(FriendRequest::ShowBadge { number, is_shown });
                }
            }
        }
        if self.tab == RULES {
            let everyone = pages::everyone(&self.rules);
            for marked in pages::marked_rules(stage) {
                let Some(rule) = self.rules.iter_mut().find(|rule| rule.group == marked.group) else { continue };
                // The server is told of all that is marked, also of what everyone sees.
                if pages::with(*rule, everyone) != marked {
                    (*rule, self.is_stale) = (marked, true);
                    requests.push(FriendRequest::SetRule(marked));
                }
            }
        }
        requests
    }
}

fn leave(stage: &mut Stage) {
    for window in [QUESTION, WINDOW] {
        stage.close(window);
    }
    for path in [DATA, CHOICE, MARKS, QUESTION] {
        stage.change(path, Value::Nil);
    }
}
