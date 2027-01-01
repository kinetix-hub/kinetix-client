// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn news(package: Output) -> DailyNews {
    let Message::Daily(news) = one(package) else { panic!("not the daily rewards") };
    *news
}

#[test]
fn the_wall_tells_what_each_day_gives() {
    let begun = Output::default().u8(0xE4).u8(2);
    let free = begun.u8(1).u8(1).u16(300).text("scroll").u8(1).u8(2).u8(2).u8(4).u8(4).u8(6);
    let told = free.u8(1).u8(3).u16(30).u16(25).u8(0).u8(2).u32(0).u32(7).u16(5);
    let thing = DailyGift::Thing { id: 300, name: "scroll".into(), amount: 1 };
    let gifts = DailyGifts {
        days: vec![
            [vec![thing], vec![DailyGift::Wildcards(4), DailyGift::CosmeticTokens(6)]],
            [vec![DailyGift::Experience { minutes: 30, percent: 25 }], vec![]],
        ],
        chances: vec![0, 7],
        streak: 5,
    };
    assert_eq!(news(told), DailyNews::Gifts(gifts));
    // A kind that does not exist.
    let bad = Output::default().u8(0xE4).u8(1).u8(1).u8(9);
    assert!(read(&mut Reader::default(), &bad.done()).is_err());
}

#[test]
fn the_wall_tells_how_the_streak_goes() {
    let begin = || Output::default().u8(0xE2).u8(1).u32(0).u8(2).u8(0);
    let wall = |state| DailyNews::Wall(DailyWall { at_shrine: true, day: 2, state, streak: 9, ..DailyWall::default() });
    assert_eq!(news(begin().u8(1).u16(4).u16(9)), wall(Streak::Lost { jokers: 4 }));
    assert_eq!(news(begin().u8(2).u32(70).u16(1).u16(9)), wall(Streak::Runs { until: 70, jokers: 1 }));
    assert_eq!(news(begin().u8(3).u16(9)), wall(Streak::Paused));
    assert_eq!(news(begin().u8(4).u16(9)), wall(Streak::New));
    let taken = Output::default().u8(0xE2).u8(0).u32(70).u8(3).u8(2).text("Come back.").u8(0).u16(9);
    let wall = DailyWall {
        opens: 70,
        day: 3,
        answer: DailyAnswer::Refused("Come back.".into()),
        streak: 9,
        ..DailyWall::default()
    };
    assert_eq!(news(taken), DailyNews::Wall(wall));
}

#[test]
fn the_wall_tells_the_rest() {
    assert_eq!(news(Output::default().u8(0xDE).u8(1)), DailyNews::Waiting(true));
    assert_eq!(news(Output::default().u8(0xE3)), DailyNews::Closed);
    let deed = DailyDeed { at: 9, by_support: true, text: "Claimed.".into(), streak: 3 };
    let past = Output::default().u8(0xE5).u8(1).u32(9).u8(1).text("Claimed.").u16(3);
    assert_eq!(news(past), DailyNews::Past(vec![deed]));
}

#[test]
fn the_calendar_has_its_days() {
    let begun = Output::default().u8(0x5A).u8(1).u8(7).u8(52).u8(2);
    let first = begun.u8(1).u32(35).u8(b'%').text("Ruse").u8(11).u8(2).u8(1).u8(1).u8(1).u32(9);
    let told = first.u8(1).u32(2).u8(b'x').text("Presents").u8(5).u8(0).u8(0).u8(0).u8(0);
    let gift = |amount, is_percent, text: &str, kind| CalendarGift { amount, is_percent, text: text.into(), kind };
    let calendar = Calendar {
        has_hint: true,
        experience: 7,
        most_wildcards: 52,
        days: vec![
            CalendarDay {
                gifts: vec![gift(35, true, "Ruse", 11)],
                state: CalendarState::Open,
                replaces: true,
                is_today: true,
                seconds: Some(9),
            },
            CalendarDay {
                gifts: vec![gift(2, false, "Presents", 5)],
                state: CalendarState::Taken,
                ..CalendarDay::default()
            },
        ],
    };
    assert_eq!(one(told), Message::Calendar(Box::new(calendar)));
}
