// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn slot(state: u8) -> Output {
    Output::default().u8(0xE8).u8(1).u8(state)
}

fn read_slot(package: Output) -> Prey {
    let Message::Prey(news) = one(package.u32(60).u8(2)) else { panic!("not about preys") };
    let PreyNews::Slot(prey) = *news else { panic!("not a slot") };
    assert_eq!((prey.slot, prey.free_in, prey.renewal), (1, 60, PreyRenewal::Lock));
    prey
}

fn rat(output: Output) -> Output {
    output.text("Rat").u16(21).bytes(&[1, 2, 3, 4, 1])
}

#[test]
fn a_prey_is_read_in_each_of_its_states() {
    let quarry = Quarry {
        name: "Rat".into(),
        outfit: Outfit { look: 21, colors: [1, 2, 3, 4], addons: 1, ..Outfit::default() },
    };
    let bonus = PreyBonus { kind: 3, percent: 40, stars: 10 };
    let kept = |output: Output| output.u8(3).u16(40).u8(10);
    let states = [
        (slot(0).u8(1), PreyState::Locked { only_store: true }),
        (slot(1), PreyState::Inactive),
        (kept(rat(slot(2))).u16(7_200), PreyState::Active { quarry: quarry.clone(), bonus, left: 7_200 }),
        (rat(slot(3).u8(1)), PreyState::Choosing { bonus: None, from: vec![quarry.clone()] }),
        (rat(kept(slot(4)).u8(1)), PreyState::Choosing { bonus: Some(bonus), from: vec![quarry] }),
        (slot(5).u16(2).u16(21).u16(22), PreyState::ChoosingAny { bonus: None, races: vec![21, 22] }),
        (kept(slot(6)).u16(1).u16(21), PreyState::ChoosingAny { bonus: Some(bonus), races: vec![21] }),
    ];
    for (package, state) in states {
        assert_eq!(read_slot(package).state, state);
    }
}

#[test]
fn the_time_and_the_prices_of_the_preys_are_read() {
    let left = one(Output::default().u8(0xE7).u8(2).u16(90));
    assert_eq!(left, Message::Prey(Box::new(PreyNews::Left { slot: 2, seconds: 90 })));
    let prices = one(Output::default().u8(0xE9).u32(1_500).u8(1).u8(5));
    assert_eq!(prices, Message::Prey(Box::new(PreyNews::Prices { list: 1_500, bonus: 1, any: 5 })));
}

#[test]
fn a_prey_in_a_state_that_does_not_exist_is_refused() {
    for package in [slot(7), slot(1).u32(0).u8(3)] {
        assert!(read(&mut Reader::default(), &package.done()).is_err());
    }
}
