// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn news(package: Output) -> TeamNews {
    let Message::Teams(news) = one(package) else { panic!("not the teams") };
    *news
}

/// Levels 8 to 100, knights and druids, and these places until 1000.
fn terms(out: Output, size: u16, places: u16, starts: u32) -> Output {
    out.u16(8).u16(100).u8(0b10010).u16(size).u16(places).u32(starts)
}

#[test]
fn the_own_team_is_read_with_who_is_in_it() {
    let begun = terms(Output::default().u8(0x2C).u8(0), 5, 3, 1000).u8(2).u16(7).u16(9);
    let told = begun.u16(2).u32(1).text("Ana").u16(60).u8(1).u8(3).u32(2).text("Bob").u16(50).u8(14).u8(1);
    let TeamNews::Own(Some(team)) = news(told) else { panic!("there is a team") };
    let goal = TeamGoal::Hunt(7, 9);
    let terms = TeamTerms { levels: (8, 100), vocations: 18, size: Some(5), places: Some(3), starts: Some(1000), goal };
    assert_eq!(team.terms, terms);
    let statuses = team.members.iter().map(|member| (member.character, member.vocation, member.status));
    assert_eq!(statuses.collect::<Vec<_>>(), [(1, 1, TeamStatus::Accepted), (2, 14, TeamStatus::Pending)]);
}

#[test]
fn a_team_that_does_not_exist_is_none() {
    assert_eq!(news(Output::default().u8(0x2C).u8(1)), TeamNews::Own(None));
    let empty = terms(Output::default().u8(0x2C).u8(0), 0, 0, 0).u8(0).u16(0);
    assert_eq!(news(empty), TeamNews::Own(None));
}

#[test]
fn the_teams_of_others_are_read() {
    let first = terms(Output::default().u8(0x2D).u8(0).u16(2).u32(7).text("Ana"), 0xFFFF, 2, 1).u8(4).u8(4);
    let told = terms(first.u32(8).text("Bob"), 0, 0xFFFF, 0).u8(1).u16(46).u8(0);
    let TeamNews::Listed(teams) = news(told) else { panic!("there are teams") };
    let asked: Vec<_> = teams.iter().map(|team| (team.terms.size, team.terms.places, team.terms.starts)).collect();
    assert_eq!(asked, [(None, Some(2), None), (None, None, None)]);
    assert_eq!((teams[0].terms.goal, teams[1].terms.goal), (TeamGoal::Other, TeamGoal::Boss(46)));
    assert_eq!((teams[0].status, teams[1].status), (TeamStatus::Rejected, TeamStatus::Outside));
    assert_eq!(news(Output::default().u8(0x2D).u8(1)), TeamNews::TooOften);
}
