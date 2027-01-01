// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::ItemParts;

use super::super::Reader;
use super::*;
use crate::bytes::Output;

/// 7 has tiers and the others are plain.
fn types(id: u16) -> Option<ItemParts> {
    Some(if id == 7 { ItemParts::TIER } else { ItemParts::default() })
}

fn page(number: u8) -> Output {
    Output::default().u8(0xDA).u8(number).u8(0)
}

/// Reads the page, which has to end where its message does.
fn read(message: Output) -> Profile {
    let package = message.done();
    let all = |bytes| Reader::default().read(bytes, &types).collect::<std::result::Result<Vec<_>, _>>();
    assert!(all(&package[..package.len() - 1]).is_err(), "cut short");
    match all(&package).unwrap().pop() {
        Some(Message::Profile(profile)) => *profile,
        other => panic!("{other:?}"),
    }
}

/// Thousandths.
fn decimal(out: Output, thousandths: i32) -> Output {
    out.u8(3).u32((i64::from(thousandths) + i64::from(i32::MAX)) as u32)
}

fn decimals(out: Output, all: impl IntoIterator<Item = i32>) -> Output {
    all.into_iter().fold(out, decimal)
}

#[test]
fn a_page_may_have_nothing_to_show() {
    let unseen = |why| read(Output::default().u8(0xDA).u8(3).u8(why));
    assert_eq!(unseen(1), Profile::Unseen { page: 3, why: Unseen::NoData });
    assert_eq!(unseen(2), Profile::Unseen { page: 3, why: Unseen::NotAllowed });
    assert_eq!(unseen(3), Profile::Unseen { page: 3, why: Unseen::MayNotInspect });
    assert_eq!(read(page(10).u8(0)), Profile::Account(None));
}

#[test]
fn the_character_is_told_by_its_looks_and_its_title() {
    let out = page(0).text("Ana").text("Druid").u16(20).u16(128).bytes(&[1, 2, 3, 4, 3]).u8(1).text("Hunter");
    let Profile::Base(base) = read(out) else { panic!() };
    assert_eq!((base.name.as_str(), base.level, base.is_own, base.title.as_str()), ("Ana", 20, true, "Hunter"));
    assert_eq!((base.outfit.look, base.outfit.colors), (128, [1, 2, 3, 4]));
}

#[test]
fn skills_are_put_in_their_places() {
    let out = page(1).u32(4_200).u32(0).u16(8).u16(1_234).u16(100).u16(0).u16(50).u16(150).u16(600).u8(1);
    let out = out.u32(150).u32(200).u32(35).u32(90).u8(100).u16(2_400).u16(110).u16(720).u16(220).u16(200);
    let out = out.u32(47_000).u32(40_000).u32(12_345).u8(2);
    let out = out.u8(1).u16(5).u16(4).u16(4).u16(50).u8(8).u16(12).u16(10).u16(11).u16(60);
    let out = out.u8(1).u8(4).u16(3).u16(50).u16(900).u16(10);
    let Profile::General(general) = read(out) else { panic!() };
    assert_eq!((general.health, general.mana, general.speed), ((150, 200), (35, 90), (220, 200)));
    assert_eq!(general.capacity, (47_000, 40_000, 12_345));
    assert_eq!(general.magic, Skill { level: 5, base: 4, loyal: 4, progress: 50 });
    assert_eq!(general.skills[2], Skill { level: 12, base: 10, loyal: 11, progress: 60 });
    assert_eq!(general.magic_of, [(4, 3)]);
    assert_eq!((general.rates.daily, general.rates.calendar), (Boost { percent: 50, seconds: 900 }, 10));
}

#[test]
fn deaths_and_kills_come_in_parts() {
    let Profile::Deaths(deaths) = read(page(3).u16(1).u16(2).u16(1).u32(5).text("a rat")) else { panic!() };
    assert_eq!((deaths.page, deaths.pages, deaths.lines), (1, 2, vec![Death { at: 5, cause: "a rat".into() }]));
    let Profile::Kills(kills) = read(page(4).u16(1).u16(1).u16(1).u32(5).text("Bob").u8(1)) else { panic!() };
    assert_eq!(kills.lines[0].kind, VictoryKind::Unjustified);
}

#[test]
fn only_secret_achievements_are_told_whole() {
    let out = page(5).u16(6).u16(40).u16(2).u16(3).u32(9).u8(0).u16(4).u32(8).u8(1);
    let Profile::Achievements(all) = read(out.text("Lucky").text("Found it").u8(2)) else { panic!() };
    assert_eq!((all.points, all.secrets, all.own[0].secret.is_none()), (6, 40, true));
    assert_eq!(all.own[1].secret, Some(("Lucky".into(), "Found it".into(), 2)));
}

#[test]
fn a_thing_in_two_places_is_one_line() {
    let out = page(6).u16(2).u16(100).u32(5).u16(7).u8(2).u32(1).u16(0).u16(1).u16(100).u32(90).u16(0).u16(0);
    let Profile::Belongings(things) = read(out) else { panic!() };
    let sword = Belonging { item: 7, tier: 2, inventory: 1, ..Belonging::default() };
    assert_eq!(things, [sword, Belonging { item: 100, inventory: 5, stash: 90, ..Belonging::default() }]);
}

#[test]
fn looks_have_colors_only_when_there_are_any() {
    let out = page(7).u16(1).u16(128).text("Citizen").u8(3).u8(1).u32(0).bytes(&[1, 2, 3, 4]);
    let Profile::Looks(looks) = read(out.u16(0).u16(1).u16(994).text("Skullfrost").u8(0).u32(0)) else { panic!() };
    assert_eq!((looks.colors, looks.mount_colors), ([1, 2, 3, 4], [0; 4]));
    assert_eq!((looks.outfits[0].addons, looks.outfits[0].origin), (3, Origin::Quest));
    assert_eq!(looks.familiars[0].name, "Skullfrost");
}

#[test]
fn what_was_bought_is_told_with_its_amounts() {
    let out = page(8).u32(60).u32(30).u8(1).text("Wisdom").u8(2).u8(3).u8(5).u8(1).u8(4).u8(1).u8(2);
    let out = out.u8(2).bytes(&[1, 3]).u8(1).text("Dress").u8(1).u16(1).u16(100).text("Lamp").u8(6);
    let Profile::Bought(bought) = read(out) else { panic!() };
    assert_eq!((bought.boosts, bought.prey_places, bought.prey_cards), ((60, 30), 3, 5));
    assert!(bought.has_weekly_tasks && bought.has_charm_expansion);
    assert_eq!((bought.hirelings, bought.hireling_jobs), (2, vec![1, 3]));
    assert_eq!(bought.house_items, [(100, "Lamp".into(), 6)]);
}

#[test]
fn badges_and_titles_are_told() {
    let out = page(10).u8(1).u8(1).u8(0).text("Scout").u8(1).u32(7).text("Fierce Hero");
    let Profile::Account(Some(account)) = read(out) else { panic!() };
    assert_eq!(
        (account.is_online, account.has_premium, account.badges),
        (true, false, vec![(7, "Fierce Hero".into())])
    );
    let out = page(11).u8(2).u8(1).u8(2).text("Hunter").text("Hunt").u8(1).u8(0);
    let Profile::Titles { shown: 2, all } = read(out) else { panic!() };
    assert_eq!((all[0].is_permanent, all[0].is_unlocked), (true, false));
}

#[test]
fn every_part_of_the_strength_is_read_in_its_place() {
    let out = decimals(page(13), (1..=29).map(|one| one * 10));
    let out = (1..=13).fold(out, |out, one| out.u16(one)).u8(8).u16(20).u16(0xFFFE).u8(4);
    let out = decimal(out, 500).u8(2);
    let out = decimal(decimal(out.u8(1).u8(3), 900), 20).u16(1).text("dragons");
    let out = decimals(decimal(decimal(out, 50).u8(1).u8(4), 70), [1, 2]);
    let out = decimals(out.u8(0), [3, 4]).u16(5).u16(6).u16(7).u16(8).u8(1).u8(1);
    let out = decimals(decimals(out, [100, 2_000]).u8(0).u8(0), [11, 12, 13]);
    let Profile::Offence(page) = read(decimal(out.u8(1).u8(6), 14)) else { panic!() };
    assert_eq!((page.critical_chance[0], page.critical_damage[0], page.life_leech[0]), (0.01, 0.08, 0.14));
    assert_eq!((page.mana_leech[0], page.onslaught[0], page.cleave), (0.19, 0.24, 0.29));
    assert_eq!((page.perfect_shot[6], page.flat_bonus, page.attack), (7, [8, 9, 10], [11, 12, 13]));
    assert_eq!((page.skill.skill, page.skill.amount, page.tactics, page.element), (8, 20.0, -2, 4));
    assert_eq!((page.converted, page.accuracy), ((0.5, 2), vec![(3, 0.9)]));
    assert_eq!(page.against, Against { powerful: 0.02, beasts: vec![("dragons".into(), 0.05)] });
    assert_eq!((page.chance_of, page.damage_of), ((vec![(4, 0.07)], 0.001, 0.002), (vec![], 0.003, 0.004)));
    assert_eq!((page.life_on_hit, page.mana_on_kill), (5, 8));
    assert_eq!(page.of_skills[0], [OfSkill { skill: 1, part: 0.1, amount: 2.0 }]);
    assert_eq!((page.alpha, page.omega, page.penetration, page.pierce), (0.011, 0.012, 0.013, vec![(6, 0.014)]));
}

#[test]
fn every_part_of_the_defence_is_read_in_its_place() {
    let out = decimal(decimals(page(14), 1..=6).u32(900).u16(300), 200).u16(4).u16(5).u16(6).u16(7).u16(8);
    let out = decimals(out.u8(6).u16(30).u16(9), 11..=15);
    let Profile::Defence(page) = read(decimal(out.u8(1).u8(0).u8(4), -50)) else { panic!() };
    assert_eq!((page.dodge[5], page.magic_shield), (0.006, (900, 300, 0.2)));
    assert_eq!((page.reflection, page.armor, page.mantra, page.defense, page.from_wheel), (4, 5, 6, [7, 8], 9));
    assert_eq!((page.skill.amount, page.mitigation[4]), (30.0, 0.015));
    assert_eq!(page.resistances, [Resistance { element: 4, part: -0.05 }]);
}

#[test]
fn the_rest_of_the_strength_is_read_in_its_place() {
    let out = decimals(page(15), 1..=15).u8(5).u8(7).u8(1).u32(100).u32(3_600).u8(0).u8(0).u8(1).u16(21).u8(2);
    let Profile::Miscellany(page) = read(decimal(out, 80).u8(0)) else { panic!() };
    assert_eq!((page.momentum[5], page.transcendence[0], page.amplification[3]), (0.006, 0.007, 0.015));
    assert_eq!((page.blessings, page.concoctions), ((5, 7), vec![(100, 3_600)]));
    assert_eq!(page.augments[1], [Augment { spell: 21, kind: 2, amount: 0.08 }]);
}
