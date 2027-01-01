// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;

use super::*;

fn answer(text: &str) -> GuildAnswer {
    match one(Output::default().u8(0x32).u8(233).text(text)) {
        Message::Guild(answer) => *answer,
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_else_our_server_tells_is_passed_over() {
    for (system, text) in [(0, ""), (231, "C\tWound\t1\t9"), (233, ""), (233, "something new\t1")] {
        assert_eq!(one(Output::default().u8(0x32).u8(system).text(text)), Message::Later(0x32));
    }
}

#[test]
fn short_answers_are_read() {
    let rules = BTreeMap::from([("enabled".to_owned(), 1), ("cost".to_owned(), 5000)]);
    assert_eq!(answer("rules\nenabled\t1\ncost\t5000"), GuildAnswer::Rules(rules));
    assert_eq!(answer("notice\t1\t0\t2"), GuildAnswer::Notice([1, 0, 2]));
    assert_eq!(answer("done\tmotto"), GuildAnswer::Done("motto".into()));
    assert_eq!(answer("problem\tfound\tgold"), GuildAnswer::Problem { asked: "found".into(), why: "gold".into() });
    assert_eq!(answer("changed\t1\t4\t9"), GuildAnswer::Changed { about_own: true, guilds: vec![4, 9] });
}

#[test]
fn the_own_guild_is_read() {
    let text = "own\nnow\t1000\nme\t7\tAna\t1\t120\t90\ninvitation\t3\tBlue\t5\t900\n\
        guild\t2\tRed Rose\t16777216\t500\t1\t0\t1\t24\t9\nleader\tAna\ndescription\tOne\\nTwo\\\\\\t\nhall\tRosewood\n\
        motto\tHi\nbank\t12345678901\nstate\t0\t1\t5\nseat\t11\t3\tthe Founder\t500\t0\n\
        rank\t11\t3\t1\tthe Leader\t0\t0\nrank\t13\t1\t20\ta Member\t2\t50\nvice\t8\tBob\nwaiting\t1\t2\t3\t4\nlater\t1";
    let GuildAnswer::Own(own) = answer(text) else { panic!() };
    assert_eq!((own.now, own.id, own.is_premium, own.level, own.gold), (1000, 7, true, 120, 90));
    assert_eq!((own.invitations[0].name.as_str(), own.invitations[0].at, own.applications.len()), ("Blue", 900, 0));
    let joined = own.joined.unwrap();
    assert_eq!((joined.page.guild.name.as_str(), joined.page.guild.members), ("Red Rose", 24));
    assert_eq!((joined.page.description.as_str(), joined.page.hall.as_deref()), ("One\nTwo\\\t", Some("Rosewood")));
    assert_eq!((joined.gold, joined.is_closed_by_war, joined.officers), (12_345_678_901, true, 5));
    assert_eq!((joined.rank, joined.level, joined.title.as_str()), (11, RankLevel::Leader, "the Founder"));
    assert_eq!((joined.ranks[1].goal, joined.ranks[1].members), (RankGoal::Level(50), 20));
    assert_eq!((joined.vices, joined.applicants, joined.wars), (vec![(8, "Bob".into())], 2, 4));
    let GuildAnswer::Own(own) = answer("own\nnow\t1\nme\t7\tAna\t0\t8\t0\nmotto\tx") else { panic!() };
    assert_eq!(own.joined, None, "no guild, whatever else comes");
}

#[test]
fn lists_have_pages() {
    let GuildAnswer::Members { guild, list } =
        answer("members\t2\t1\t3\t101\n7\tAna\t4\t120\t1\t11\t3\tthe Leader\tx\t500\t0\t1\t0\n8\tBob")
    else {
        panic!()
    };
    assert_eq!((guild, list.page, list.pages, list.total, list.entries.len()), (2, 1, 3, 101, 2));
    let ana = &list.entries[0];
    assert_eq!((ana.who.name.as_str(), ana.who.vocation, ana.who.at, ana.level), ("Ana", 4, 500, RankLevel::Leader));
    assert!(ana.is_premium && !ana.is_held && ana.who.is_online);
    assert_eq!(list.entries[1].who.level, 0, "what is missing counts as nothing");
    let GuildAnswer::Applications(list) = answer("applications\t0\t1\t1\n7\tAna\t4\t120\t1\t500\tPlease") else {
        panic!()
    };
    assert_eq!((list.entries[0].at, list.entries[0].message.as_str()), (500, "Please"));
    let GuildAnswer::Guilds(list) = answer("list\t0\t1\t1\n2\tRed Rose\t5\t24\t9\t1\t0") else { panic!() };
    assert!(list.entries[0].is_active && !list.entries[0].takes_applications && list.entries[0].online == 9);
    let GuildAnswer::News(list) = answer("news\t0\t1\t1\n10\t14\tAna\t\t500\t") else { panic!() };
    assert_eq!((list.entries[0].kind, list.entries[0].gold), (14, 500));
    let GuildAnswer::Events(list) = answer("events\t0\t1\t1\n1\t2\tRed\t5\t99\t1\tHunt\tAna\tCome") else { panic!() };
    assert_eq!((list.entries[0].title.as_str(), list.entries[0].starts_at), ("Hunt", 99));
}

#[test]
fn wars_that_are_wanted_and_that_go_on_come_together() {
    let text = "wars\t2\nwar\t1\t3\tBlue\t5\t10\t4\t100\t50\t90\t1000\t2000\n\
        offer\t2\t4\tGreen\t5\t30\t100\t0\t0\t60\t0\t1\t0\tReady?";
    let GuildAnswer::Wars { guild: 2, wars, offers } = answer(text) else { panic!() };
    assert_eq!((wars[0].kills, wars[0].deaths, wars[0].ends_at, wars[0].enemy_fee), (10, 4, 90, 2000));
    assert!(offers[0].is_own_turn && !offers[0].is_own && !offers[0].is_accepted);
    assert_eq!((offers[0].days, offers[0].comment.as_str()), (30, "Ready?"));
    let GuildAnswer::PastWars { guild: 2, list } = answer("past-wars\t2\t0\t1\t1\n1\t3\tBlue\t9\t8\t1\t2\t3\t1\t500")
    else {
        panic!()
    };
    assert_eq!((list.entries[0].how, list.entries[0].result, list.entries[0].prize), (3, 1, 500));
}

#[test]
fn an_emblem_is_one_number() {
    let emblem = GuildEmblem { pattern: 2, colors: [87, 79], symbol: 1 };
    assert_eq!(emblem.number(), 0x0257_4F01);
    assert_eq!(GuildEmblem::of(0x0257_4F01), Some(emblem));
    for unknown in [0, 0x1500_0000, 0x0100_002F] {
        assert_eq!(GuildEmblem::of(unknown), None);
    }
}
