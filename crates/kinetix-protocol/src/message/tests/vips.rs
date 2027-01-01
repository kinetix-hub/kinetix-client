// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn news(package: Output) -> VipNews {
    let Message::Vips(news) = one(package) else { panic!("not the list") };
    *news
}

#[test]
fn the_list_and_its_groups_are_read() {
    let told = Output::default().u8(0xD2).u32(7).text("Ana").text("friend").u32(3).u8(1).u8(1).u8(2).u8(1).u8(4);
    let ana = Vip {
        number: 7,
        name: "Ana".into(),
        about: "friend".into(),
        icon: 3,
        tells: true,
        state: VipState::Online,
        groups: vec![1, 4],
    };
    assert_eq!(news(told), VipNews::Told(ana));
    let moved = |state| news(Output::default().u8(0xD3).u32(7).u8(state));
    let states = [VipState::Offline, VipState::Online, VipState::Pending, VipState::Training, VipState::Online];
    for (code, state) in (0..).zip(states.into_iter().chain([VipState::Offline])) {
        assert_eq!(moved(code), VipNews::Moved { number: 7, state });
    }
    let groups = Output::default().u8(0xD4).u8(2).u8(1).text("Enemies").u8(0).u8(4).text("Hunt").u8(1).u8(4);
    let group = |number, name: &str, is_own| VipGroup { number, name: name.into(), is_own };
    let all = vec![group(1, "Enemies", false), group(4, "Hunt", true)];
    assert_eq!(news(groups), VipNews::Groups { all, free: 4 });
}
