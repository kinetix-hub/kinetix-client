// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a team may be made for: the places of the map, the bosses and the quests, with their names.

use kinetix_assets::Region;
use kinetix_protocol::TeamGoal;
use kinetix_ui::Value;

use crate::game::Game;
use crate::stage::Stage;

pub const KINDS: [&str; 4] = ["boss", "hunt", "quest", "other"];

/// Something to do together, as the player reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub kind: &'static str,
    /// The kind in the language of the player.
    pub title: String,
    pub name: String,
    /// Other names of the place.
    pub alias: String,
}

impl Named {
    /// Whether all these words, in small letters, are in the texts, or in the other one.
    pub fn has(&self, words: &str, other: &str) -> bool {
        let text = format!("{} {} {} {other}", self.title, self.name, self.alias).to_lowercase();
        words.split_whitespace().all(|word| text.contains(word))
    }

    pub fn order(&self) -> (String, String) {
        (self.title.to_lowercase(), self.name.to_lowercase())
    }

    /// What the rows of both tables show of it.
    pub fn shown(&self) -> [(&'static str, Value); 3] {
        let alias = if self.alias.is_empty() { Value::Nil } else { self.alias.as_str().into() };
        [("title", self.title.as_str().into()), ("name", self.name.as_str().into()), ("about", alias)]
    }
}

/// One that the files do not know is as one that was not told.
pub fn name(goal: TeamGoal, game: &Game, stage: &Stage) -> Named {
    let region = |number| game.world.region(number);
    let boss = |number| game.races.find(number).filter(|race| race.is_boss);
    let (kind, name, alias) = match goal {
        TeamGoal::Boss(number) => ("boss", boss(number).map(|race| &*race.name), None),
        TeamGoal::Hunt(area, part) => {
            let place = region(if part == 0 { area } else { part });
            ("hunt", place.map(|place| &*place.name), place.map(|place| &*place.alias))
        }
        TeamGoal::Quest(number) => ("quest", game.quests.find(number), None),
        TeamGoal::Other => ("other", None, None),
    };
    let text = |name: &str| stage.interface.translate(&format!("social.teams.{name}"), &[]);
    Named {
        kind,
        title: text(&format!("kinds.{kind}")),
        name: name.map_or_else(|| text("unspecified"), str::to_owned),
        alias: alias.unwrap_or_default().to_owned(),
    }
}

/// Everything that the player may choose, by kind and by name.
pub fn all(game: &Game, stage: &Stage) -> Vec<(TeamGoal, Named)> {
    let mut goals = vec![TeamGoal::Boss(0), TeamGoal::Hunt(0, 0), TeamGoal::Quest(0), TeamGoal::Other];
    for area in game.world.regions().iter().filter(|region| region.is_area && !region.is_apart) {
        goals.extend(places(area));
    }
    let bosses = game.races.all().filter(|race| race.is_boss && !race.is_apart);
    goals.extend(bosses.map(|boss| TeamGoal::Boss(boss.number)));
    goals.extend(game.quests.iter().map(|(number, _)| TeamGoal::Quest(number)));
    let mut all: Vec<_> = goals.into_iter().map(|goal| (goal, name(goal, game, stage))).collect();
    all.sort_by_cached_key(|(_, named)| named.order());
    all
}

/// The parts of an area, and all of it when there is more than one.
fn places(area: &Region) -> impl Iterator<Item = TeamGoal> + '_ {
    let whole = (area.subareas.len() > 1).then_some(0);
    whole.into_iter().chain(area.subareas.iter().copied()).map(|part| TeamGoal::Hunt(area.number, part))
}
