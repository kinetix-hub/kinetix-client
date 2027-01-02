// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_bot::Deal;

use super::*;

const fn at(x: u16, y: u16, z: u8) -> Position {
    Position { x, y, z }
}

const OLD: &str = "goto:100,200,7
goto:104,200,7,1
function:[[
TargetBot.enableLuring()
goto:1,1,1
return true
]]
goto:105,201,8
label: hunt of the big and bad wolves
use:106,201,8
usewith:3003,107,201,8
delay:1500
say:utevo lux
npcsay:hi, trade
Bank:deposit,Naji
bank:withdraw,Naji,500
bank:balance,Naji
buysupplies:Xodet
sellall:
travel:Captain Bluebear,Carlin
depositor:no
supplycheck:hunt,10,20,7
gotolabel:hunt
goto:99999,1,7
config:{\"useDelay\":400}
extensions:[[
{ \"Supply\": {} }
]]
";

#[test]
fn a_route_of_the_older_bot_is_brought_without_its_scripts() {
    let brought = cfg::read(OLD);
    let here = at(107, 201, 8);
    let talk = |npc: &str, deal| Step::Talk { at: here, npc: npc.into(), deal };
    let steps = [
        Step::Walk(at(100, 200, 7)),
        Step::Stairs(at(104, 200, 7), Way::SouthEast),
        Step::Walk(at(105, 201, 8)),
        Step::Label("hunt of the big and".into()),
        Step::Use { at: at(106, 201, 8), item: 0 },
        Step::UseWith { at: here, item: 3003 },
        Step::Wait(2),
        Step::Say("utevo lux".into()),
        talk("", Deal::Say("hi, trade".into())),
        talk("Naji", Deal::Bank),
        talk("Naji", Deal::Withdraw(500)),
        talk("Xodet", Deal::Buy),
        talk("Captain Bluebear", Deal::Travel("Carlin".into())),
        Step::Keep(here),
        Step::Check("hunt".into()),
        Step::Jump("hunt".into()),
    ];
    assert_eq!(brought.steps, steps);
    let left =
        [("bank", 1), ("function", 1), ("goto", 1), ("sellall", 1)].map(|(kind, count)| (kind.to_owned(), count));
    assert_eq!((brought.left, brought.guessed), (left.into(), 1));
    assert!(cfg::read("").steps.is_empty() && cfg::read("bank:\nsay:\n:x\nusewith:,,,\ndelay:-5").steps.len() == 1);
}

#[test]
fn a_route_of_the_otclient_is_brought() {
    let text = r#"{"format": 1, "steps": [
        {"kind": "walk", "x": 100, "y": 200, "z": 7},
        {"kind": "stairs", "x": 101, "y": 200, "z": 7, "dir": 6},
        {"kind": "use", "x": 101, "y": 200, "z": 8, "item": 0},
        {"kind": "npc", "x": 101, "y": 200, "z": 8, "npc": "", "text": "hi,yes"},
        {"kind": "bank", "x": 101, "y": 200, "z": 8, "npc": "Naji", "amount": 0},
        {"kind": "bank", "x": 101, "y": 200, "z": 8, "npc": "Naji", "amount": 90},
        {"kind": "deposit", "x": 101, "y": 200, "z": 8},
        {"kind": "stairs", "x": 101, "y": 200, "z": 7, "dir": 9},
        {"kind": "fly"}, 5]}"#;
    let brought = json::read(text).unwrap();
    let here = at(101, 200, 8);
    let talk = |npc: &str, deal| Step::Talk { at: here, npc: npc.into(), deal };
    let steps = [
        Step::Walk(at(100, 200, 7)),
        Step::Stairs(at(101, 200, 7), Way::SouthWest),
        Step::Use { at: here, item: 0 },
        talk("", Deal::Say("hi,yes".into())),
        talk("Naji", Deal::Bank),
        talk("Naji", Deal::Withdraw(90)),
        Step::Keep(here),
    ];
    assert_eq!(brought.steps, steps);
    assert_eq!(brought.left, [("", 1), ("fly", 1), ("stairs", 1)].map(|(kind, count)| (kind.to_owned(), count)).into());
    for wrong in ["", "{}", "[]", r#"{"format": 2, "steps": []}"#, r#"{"format": 1, "steps": 5}"#] {
        assert_eq!(json::read(wrong), None, "{wrong}");
    }
}

#[test]
fn the_files_are_found_and_get_a_free_name() {
    let folder = std::env::temp_dir().join(format!("kinetix-import-{}", std::process::id()));
    let older = folder.join("bot/vBot/cavebot_configs");
    fs::create_dir_all(&older).unwrap();
    fs::create_dir_all(folder.join(ITS_ROUTES)).unwrap();
    fs::write(older.join("Wolves_1.cfg"), OLD).unwrap();
    fs::write(older.join("notes.txt"), "x").unwrap();
    fs::write(folder.join("bot-routes/rats.json"), "{}").unwrap();
    let found = of_otclient(&folder);
    let read: Vec<_> = found.iter().map(|source| read(source).is_some()).collect();
    fs::remove_dir_all(&folder).unwrap();
    let names: Vec<_> = found.iter().map(|source| (source.name.as_str(), source.group.as_str())).collect();
    assert_eq!((names, read), (vec![("rats", ITS_ROUTES), ("Wolves_1", "vBot")], vec![false, true]));
    let problem = |name: &str| (name == "Wolves 1").then_some("taken-name");
    assert_eq!(free_name("Wolves_1", problem).as_deref(), Some("Wolves 1 2"));
    assert_eq!(free_name("../..", |_| None).as_deref(), Some("Route"));
    assert_eq!(free_name("a", |_| Some("many-routes")), None);
}
