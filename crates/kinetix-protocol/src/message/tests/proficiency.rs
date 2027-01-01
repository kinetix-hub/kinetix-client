// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn news(package: Output) -> ProficiencyNews {
    let Message::Proficiency(news) = one(package) else { panic!("not about weapons") };
    *news
}

#[test]
fn what_is_known_about_a_weapon_is_read() {
    let start = |code: u8| Output::default().u8(code);
    let held = |weapon, experience, may_pick| ProficiencyNews::Held { weapon, experience, may_pick };
    assert_eq!(news(start(0x5C).u16(0).u32(0).u8(0)), held(None, 0, false));
    assert_eq!(news(start(0x5C).u16(300).u32(70_000).u8(1)), held(Some(300), 70_000, true));
    let shaped = ShapedPerk { at: (1, 2), option: 285, rank: 4 };
    let package = start(0xC4).u16(300).u32(9).u8(2).bytes(&[0, 0, 1, 2]).u8(1).bytes(&[1, 2]).u16(285).u8(4);
    let skill = WeaponSkill { weapon: 300, experience: 9, picked: vec![(0, 0), (1, 2)], shaped: vec![shaped] };
    assert_eq!(news(package), ProficiencyNews::Weapon(skill));
    let package = start(0xBB).u16(300).bytes(&[1, 2, 2]).u16(285).u8(4).u16(1).u8(5);
    let offers = vec![shaped, ShapedPerk { at: (1, 2), option: 1, rank: 5 }];
    assert_eq!(news(package), ProficiencyNews::Offers { weapon: 300, offers });
}
