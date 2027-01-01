// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bestiary: its classes, the creatures of one of them or of a search, and the page of a creature.

use kinetix_assets::{Race, Races};
use kinetix_protocol::{BeastClass, BeastLine, BeastNews, BeastPage, BeastRequest};
use kinetix_ui::Value;

use super::tracker::Tracker;
use super::{CHOICE, DATA, beast_page, number, put, take, taken};
use crate::stage::Stage;

/// Three lines of five.
const ON_A_PAGE: usize = 15;
pub const LAST_STAGE: u8 = 4;
/// The charm points of the first Echo Warden that falls, by how hard the creature is. The server does not tell them.
const WARDEN_POINTS: [u32; 6] = [1, 2, 5, 10, 15, 30];
pub const DIFFICULTIES: [&str; 6] = ["harmless", "trivial", "easy", "medium", "hard", "challenging"];
pub const RARITIES: [&str; 4] = ["common", "uncommon", "rare", "very-rare"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Place {
    #[default]
    Classes,
    Creatures,
    Creature,
}

#[derive(Default)]
pub struct Bestiary {
    place: Place,
    classes: Vec<BeastClass>,
    /// The class that is seen, or nothing for a search.
    class: String,
    creatures: Vec<BeastLine>,
    masteries: u16,
    creature: Option<Box<BeastPage>>,
    /// The creature that was asked for, until it comes.
    awaited: Option<u16>,
    awaits_creatures: bool,
    /// Where the player was before it saw the creature.
    before: Place,
    /// Which page of the classes, and of the creatures.
    turned: [usize; 2],
    is_stale: bool,
    /// Something new is known of a creature that may be in sight.
    has_news: bool,
}

/// How a creature is shown. Without its name in the files of the game, it still has its number.
pub fn look(race: Option<&Race>, is_shadow: bool) -> Value {
    let Some(race) = race else { return Value::Nil };
    if race.outfit == 0 {
        return Value::map([("id", number(race.item)), ("is-shadow", is_shadow.into())]);
    }
    let colors = race.colors.map(|color| number(color.into()));
    Value::map([
        ("outfit", number(race.outfit)),
        ("colors", Value::List(colors.into())),
        ("addons", number(race.addons.into())),
        ("is-shadow", is_shadow.into()),
    ])
}

pub fn name(race: Option<&Race>, number: u16) -> Value {
    race.map_or_else(|| format!("#{number}"), |race| race.name.to_string()).into()
}

/// What is marked on the picture of a creature: its Animus Mastery, and that an Echo Warden of its kind fell.
pub fn marks(line: &BeastLine, masteries: u16) -> [(&'static str, Value); 3] {
    let mastery = (line.mastery > 0)
        .then(|| Value::map([("bonus", Value::Number(f64::from(line.mastery) / 10.0)), ("count", number(masteries))]));
    let points = line.rank.and_then(|rank| WARDEN_POINTS.get(usize::from(rank.difficulty)));
    [
        ("mastery", mastery.unwrap_or(Value::Nil)),
        ("has-warden", line.warden.into()),
        ("warden-points", points.filter(|_| line.warden).map_or(Value::Nil, |&points| points.into())),
    ]
}

impl Bestiary {
    pub fn hear(&mut self, news: &BeastNews) {
        match news {
            BeastNews::Classes(classes) => {
                self.classes = classes.iter().filter(|class| class.creatures > 0).cloned().collect();
                self.classes.sort_by_cached_key(|class| class.name.to_lowercase());
            }
            BeastNews::List { class, beasts, masteries } => {
                let was_awaited = std::mem::take(&mut self.awaits_creatures);
                if *class != self.class {
                    return;
                }
                (self.creatures, self.masteries) = (beasts.clone(), *masteries);
                if was_awaited {
                    self.place = Place::Creatures;
                }
            }
            BeastNews::Page(page) => {
                let race = page.line.race;
                let is_seen = self.creature.as_ref().is_some_and(|seen| seen.line.race == race);
                if self.awaited == Some(race) {
                    if self.place != Place::Creature {
                        self.before = self.place;
                    }
                    (self.place, self.awaited) = (Place::Creature, None);
                } else if !is_seen {
                    return;
                }
                self.creature = Some(page.clone());
            }
            BeastNews::Learned(_) => self.has_news = true,
            BeastNews::Charms(_) | BeastNews::Bosses(_) | BeastNews::Followed { .. } => return,
        }
        self.is_stale = true;
    }

    /// The creature whose page is seen.
    pub fn creature(&self) -> Option<&BeastLine> {
        self.creature.as_ref().filter(|_| self.place == Place::Creature).map(|page| &page.line)
    }

    pub fn can_go_back(&self) -> bool {
        self.place != Place::Classes
    }

    /// The window opened, and has nothing yet.
    pub fn begin(&mut self) {
        *self = Self { is_stale: true, ..Self::default() };
    }

    pub fn look_at(&mut self, race: u16) -> BeastRequest {
        self.awaited = Some(race);
        BeastRequest::Show(race)
    }

    fn list(&mut self, class: String) {
        self.class = class;
        self.turned[1] = 0;
        self.awaits_creatures = true;
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, races: &Races, tracker: &Tracker, stage: &mut Stage) -> Vec<BeastRequest> {
        let mut requests = Vec::new();
        if let Some(Value::Text(class)) = take(stage, "class") {
            self.list(class.clone());
            requests.push(BeastRequest::Class(class));
        }
        if let Some(race) = taken(stage, "show") {
            requests.push(self.look_at(race));
        }
        if take(stage, "find").is_some() {
            requests.extend(self.find(races, stage));
        }
        if take(stage, "back").is_some() {
            self.go_back();
        }
        if let Some(way) = take(stage, "turn").and_then(|way| way.number()) {
            self.turn(way > 0.0);
        }
        if let Some(race) = taken(stage, "follow") {
            let on = !tracker.follows(race);
            if !on || !tracker.is_full() {
                requests.push(BeastRequest::Follow { race, on });
            }
        }
        if std::mem::take(&mut self.has_news) {
            requests.extend(self.ask_again());
        }
        if std::mem::take(&mut self.is_stale) {
            self.show(races, stage);
        }
        self.show_followed(tracker, stage);
        requests
    }

    /// The names are only in the files of the client, and the server tells which of them the character knows.
    fn find(&mut self, races: &Races, stage: &mut Stage) -> Option<BeastRequest> {
        let path = format!("{CHOICE}.search");
        let search = stage.text(&path).trim().to_lowercase();
        stage.change(&path, "".into());
        if search.is_empty() {
            return None;
        }
        let found = races.named(&search);
        self.list(String::new());
        self.creatures.clear();
        if found.is_empty() {
            (self.awaits_creatures, self.place, self.is_stale) = (false, Place::Creatures, true);
            return None;
        }
        Some(BeastRequest::Races(found))
    }

    fn go_back(&mut self) {
        self.place = match self.place {
            Place::Creature => self.before,
            Place::Creatures | Place::Classes => Place::Classes,
        };
        (self.awaited, self.awaits_creatures, self.is_stale) = (None, false, true);
    }

    fn turn(&mut self, forward: bool) {
        let (last, Some(page)) = (self.last(), self.turned.get_mut(self.place as usize)) else { return };
        *page = if forward { *page + 1 } else { page.saturating_sub(1) }.min(last);
        self.is_stale = true;
    }

    /// The last page of what is seen, from 0.
    fn last(&self) -> usize {
        let count = match self.place {
            Place::Classes => self.classes.len(),
            Place::Creatures => self.creatures.len(),
            Place::Creature => 0,
        };
        count.saturating_sub(1) / ON_A_PAGE
    }

    /// What is in sight, which is no longer as it was told.
    fn ask_again(&self) -> Option<BeastRequest> {
        match self.place {
            Place::Classes => Some(BeastRequest::Open),
            Place::Creatures if self.creatures.is_empty() => None,
            Place::Creatures if self.class.is_empty() => {
                Some(BeastRequest::Races(self.creatures.iter().map(|line| line.race).collect()))
            }
            Place::Creatures => Some(BeastRequest::Class(self.class.clone())),
            Place::Creature => self.creature.as_ref().map(|page| BeastRequest::Show(page.line.race)),
        }
    }

    fn show(&mut self, races: &Races, stage: &mut Stage) {
        let last = self.last();
        let page = self.turned.get(self.place as usize).map_or(0, |page| (*page).min(last));
        let from = page * ON_A_PAGE;
        let mut shown = vec![
            ("page", (page as u32 + 1).into()),
            ("pages", (last as u32 + 1).into()),
            ("is-first", (page == 0).into()),
            ("is-last", (page == last).into()),
            ("can-back", self.can_go_back().into()),
        ];
        match (self.place, &self.creature) {
            (Place::Classes, _) => {
                let classes = self.classes.iter().skip(from).take(ON_A_PAGE).map(class_row);
                shown.extend([("place", "classes".into()), ("classes", Value::List(classes.collect()))]);
            }
            (Place::Creature, Some(creature)) => {
                shown.extend([("place", "creature".into()), ("creature", beast_page::shown(creature, races))]);
            }
            _ => {
                let creatures = self.creatures.iter().skip(from).take(ON_A_PAGE);
                let creatures = creatures.map(|line| self.creature_row(line, races)).collect();
                shown.extend([("place", "creatures".into()), ("creatures", Value::List(creatures))]);
            }
        }
        stage.change(&format!("{DATA}.bestiary"), Value::map(shown));
    }

    fn creature_row(&self, line: &BeastLine, races: &Races) -> Value {
        let race = races.find(line.race);
        let is_known = line.stage > 0;
        let rows = [
            ("number", number(line.race)),
            ("is-known", is_known.into()),
            ("name", if is_known { name(race, line.race) } else { Value::Nil }),
            ("look", look(race, !is_known)),
            ("step", u32::from(line.stage.saturating_sub(1)).into()),
            ("is-done", (line.stage >= LAST_STAGE).into()),
            ("is-very-rare", line.rank.is_some_and(|rank| usize::from(rank.rarity) + 1 == RARITIES.len()).into()),
        ];
        Value::map(rows.into_iter().chain(marks(line, self.masteries)))
    }

    /// It is only marked after the server agrees.
    fn show_followed(&self, tracker: &Tracker, stage: &mut Stage) {
        let page = self.creature.as_ref().filter(|_| self.place == Place::Creature);
        let follows = page.is_some_and(|page| tracker.follows(page.line.race));
        put(stage, &format!("{DATA}.follows"), follows.into());
        put(stage, &format!("{DATA}.is-full"), (!follows && tracker.is_full()).into());
    }
}

/// The picture of a class has its name, in small letters.
fn class_row(class: &BeastClass) -> Value {
    Value::map([
        ("name", class.name.as_str().into()),
        ("picture", class.name.to_lowercase().replace(' ', "-").into()),
        ("creatures", number(class.creatures)),
        ("known", number(class.known)),
    ])
}
