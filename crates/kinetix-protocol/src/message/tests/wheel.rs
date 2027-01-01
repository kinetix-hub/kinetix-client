// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn news(package: Output) -> WheelNews {
    let Message::Wheel(news) = one(package) else { panic!("not the wheel") };
    *news
}

fn whole() -> Output {
    let mut points = [0; SLICES * 2];
    (points[0], points[71]) = (50, 1);
    let begun = Output::default().u8(0x5F).u32(9).u8(1).u8(2).u8(5).u16(100).u16(20).bytes(&points);
    let extras = begun.u16(1).u16(300).u8(5).u8(1).u16(7);
    let gems = extras.u8(0b1000_0001).u16(5).u16(6).u16(2).u16(5).u8(0).u8(0).u8(31);
    gems.u16(6).u8(1).u8(2).bytes(&[1, 2, 76]).u8(1).bytes(&[31, 3]).u8(0)
}

#[test]
fn the_wheel_tells_points_vessels_and_gems() {
    assert_eq!(news(Output::default().u8(0x5F).u32(9).u8(0)), WheelNews::Told { player: 9, wheel: None });
    let WheelNews::Told { player: 9, wheel: Some(wheel) } = news(whole()) else { panic!("not told") };
    assert_eq!((wheel.access, wheel.vocation, wheel.level_points, wheel.extra_points), (WheelAccess::Add, 5, 100, 20));
    assert_eq!((wheel.slices[0], wheel.slices[35]), (50, 256));
    assert_eq!((wheel.scrolls, wheel.has_shrines, wheel.bought), (vec![(300, 5)], true, 7));
    assert_eq!((wheel.vessels[0], wheel.vessels[1], wheel.vessels[7]), (Some(5), None, Some(6)));
    let gem = WheelGem { id: 6, is_locked: true, quality: 2, mods: [1, 2, 76] };
    assert_eq!(wheel.gems, [WheelGem { id: 5, is_locked: false, quality: 0, mods: [31, 0, 0] }, gem]);
    assert_eq!((wheel.basic_grades, wheel.supreme_grades), (vec![(31, 3)], vec![]));
    assert_eq!(wheel.gems[0].mods().collect::<Vec<_>>(), [31]);
}

#[test]
fn what_came_of_a_gem_is_read() {
    assert_eq!(news(Output::default().u8(0xC5).u8(0).u16(300)), WheelNews::Revealed(300));
    let reshaped = Output::default().u8(0xC5).u8(1).u8(1).bytes(&[3, 4]);
    assert_eq!(news(reshaped), WheelNews::Reshaped { quality: 1, mods: [3, 4, 0] });
}

#[test]
fn a_wheel_that_ends_early_or_is_not_one_is_refused() {
    let package = whole().done();
    for size in 1..package.len() {
        assert!(read(&mut Reader::default(), &package[..size]).is_err(), "{size}");
    }
    let refused = |out: Output| read(&mut Reader::default(), &out.done()).is_err();
    assert!(refused(Output::default().u8(0xC5).u8(1).u8(3).bytes(&[0; 4])), "a quality that does not exist");
    assert!(refused(Output::default().u8(0x5F).u32(9).u8(1).u8(1).u8(6).bytes(&[0; 90])), "a vocation as well");
}
