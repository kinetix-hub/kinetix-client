// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The tasks of the week: creatures to hunt, things to bring and what they are worth when it ends.

use kinetix_assets::{Appearances, Races};
use kinetix_protocol::{WeeklyDelivery, WeeklyKill, WeeklyTasks};
use kinetix_ui::{Interface, Value};

use super::{amount, difficulties};
use crate::containers::title;
use crate::cyclopedia::bestiary::{look, name};

const HOUR: u64 = 3600;
const DAY: u64 = 86_400;
/// From so many finished tasks on, the points are worth so many times more. The bar ends where the last one does.
const TIMES: [(u8, u32); 5] = [(0, 1), (4, 2), (8, 3), (12, 5), (16, 8)];
const MOST_TASKS: u8 = 18;
/// Hunting task points of each creature hunted, by the difficulty, and of each thing brought.
const KILL_POINTS: [u32; 4] = [25, 50, 100, 110];
const DELIVERY_POINTS: u32 = 75;

fn times(done: u8) -> u32 {
    TIMES.iter().take_while(|(least, _)| *least <= done).last().map_or(1, |(_, times)| *times)
}

/// Seconds until what is left is written in another way.
pub fn next_change(left: u64) -> Option<u64> {
    (left > 0).then(|| left % if left > DAY { DAY } else { HOUR } + 1)
}

fn left_text(left: u64, interface: &Interface) -> String {
    let (key, number) = if left >= DAY { ("days-left", left / DAY) } else { ("hours-left", left / HOUR) };
    interface.translate(&format!("task-board.{key}"), &[("number", amount(number))])
}

fn kill(kill: WeeklyKill, races: &Races, interface: &Interface) -> Value {
    let (race, is_any) = (races.find(kill.race), kill.race == 0);
    let name = if is_any { interface.translate("task-board.any-creature", &[]).into() } else { name(race, kill.race) };
    Value::map([
        ("name", name),
        ("look", look(race, false)),
        ("is-any", is_any.into()),
        ("current", u32::from(kill.current).into()),
        ("required", u32::from(kill.required).into()),
        ("is-done", (kill.current >= kill.required).into()),
        ("is-complete", (kill.is_beast_complete && !is_any).into()),
    ])
}

pub fn name_of(item: u32, files: &Appearances) -> String {
    title(u16::try_from(item).map_or("", |item| files.name(item)))
}

fn delivery(one: &WeeklyDelivery, files: &Appearances) -> Value {
    Value::map([
        ("number", u32::from(one.index).into()),
        ("item", Value::map([("id", one.item.into())])),
        ("name", name_of(one.item, files).into()),
        ("owned", amount(one.owned.into())),
        ("required", amount(one.required.into())),
        ("has-enough", (one.owned >= one.required).into()),
        ("is-done", one.is_done.into()),
    ])
}

pub fn shown(week: &WeeklyTasks, left: u64, races: &Races, files: &Appearances, interface: &Interface) -> Value {
    let done = week.kills_done.saturating_add(week.deliveries_done);
    let kill_points = KILL_POINTS.get(usize::from(week.difficulty)).copied().unwrap_or_default();
    let sum = [
        ("kills", u32::from(week.kills_done).into()),
        ("kill-points", kill_points.into()),
        ("deliveries", u32::from(week.deliveries_done).into()),
        ("delivery-points", DELIVERY_POINTS.into()),
        ("times", times(done).into()),
        ("points", amount(week.points.into())),
    ];
    let experience = [
        ("kill", interface.number(week.kill_experience.into()).into()),
        ("delivery", interface.number(week.delivery_experience.into()).into()),
    ];
    let is_same = week.kill_experience == week.delivery_experience;
    let experience_key = if is_same { "task-board.experience" } else { "task-board.experience-of-each" };
    let all_kills = std::iter::once(week.any).chain(week.kills.iter().copied());
    let percent = f64::from(done.min(MOST_TASKS)) * 100.0 / f64::from(MOST_TASKS);
    // The first week of a character has no results.
    let has_results = week.is_choosing && !week.kills.is_empty() && !week.deliveries.is_empty();
    Value::map([
        ("kills", Value::List(all_kills.map(|one| kill(one, races, interface)).collect())),
        ("deliveries", Value::List(week.deliveries.iter().map(|one| delivery(one, files)).collect())),
        ("can-expand", (!week.has_expansion).into()),
        ("experience", interface.translate(experience_key, &experience).into()),
        ("percent", Value::Number(percent)),
        ("points", amount(week.points.into())),
        ("soulseals", amount(week.soulseals.into())),
        ("sum", interface.translate("task-board.sum", &sum).into()),
        ("left", left_text(left, interface).into()),
        ("is-ending", (left > 0 && left < DAY).into()),
        ("is-choosing", week.is_choosing.into()),
        ("has-results", has_results.into()),
        ("kills-done", u32::from(week.kills_done).into()),
        ("kills-all", (week.kills.len() as u32 + 1).into()),
        ("deliveries-done", u32::from(week.deliveries_done).into()),
        ("deliveries-all", (week.deliveries.len() as u32).into()),
        ("difficulties", difficulties(week.hardest, interface)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_finished_tasks_make_the_points_worth_more() {
        let all = [0, 3, 4, 8, 12, 15, 16, 18, 200].map(times);
        assert_eq!(all, [1, 1, 2, 3, 5, 5, 8, 8, 8]);
    }

    #[test]
    fn what_is_left_changes_when_a_day_or_an_hour_ends() {
        assert_eq!(next_change(0), None);
        assert_eq!(next_change(HOUR - 1), Some(HOUR), "the end of the week");
        assert_eq!(next_change(2 * DAY), Some(1));
        assert_eq!(next_change(2 * DAY + 5), Some(6));
        assert_eq!(next_change(DAY), Some(1), "then it is counted in hours");
        assert_eq!(next_change(HOUR), Some(1));
    }
}
