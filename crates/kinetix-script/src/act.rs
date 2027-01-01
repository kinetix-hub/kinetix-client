// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! `game`: what scripts can make the character do.

use mlua::Lua;

use crate::access::{Access, Permission, Turn};
use crate::script::Command;
use crate::trade;

/// What a script asks of the character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameCommand {
    /// Stops attacking, following and walking.
    Stop,
    /// Shows, in the same window, the container that this one is in.
    OpenParent(u8),
    /// Counted from 1.
    TurnPage {
        window: u8,
        page: u16,
    },
    /// Shows only one kind of thing.
    Filter {
        window: u8,
        filter: u8,
    },
    /// `by` is the place in `ORDERS`, and one more when it is backwards.
    Sort {
        window: u8,
        by: u8,
        containers_first: bool,
        nested: bool,
    },
    /// Sends what is inside to the containers chosen for each kind of thing.
    Distribute {
        window: u8,
        nested: bool,
    },
    /// By the number of the creature, or zero for nobody.
    Attack(u32),
    Follow(u32),
    InviteToParty(u32),
    /// The one of who invited the character.
    JoinParty(u32),
    RevokeInvitation(u32),
    PassLeadership(u32),
    LeaveParty,
    ShareExperience(bool),
    /// Takes the side of this one in a fight between players.
    JoinFight(u32),
    /// Asks for the window about the blessings.
    AskBlessings,
    /// Whether it goes after who it attacks.
    Chase(bool),
    /// Whether it only reaches the players that its way of fighting allows.
    Secure(bool),
    /// The place in `MODES`.
    FightAs(u8),
    /// Answers the window that asks how many are moved. False gives up.
    ChooseAmount(bool),
    /// Answers the window that says what a button does.
    Assign(Answer),
    /// Lets the player point at the thing that a button will use.
    ChooseObject,
    /// Takes away what every button of a bar does.
    ClearBar(u8),
    /// What was pressed in the pages with the hotkeys.
    Hotkeys(HotkeyStep),
    /// Moves the small map to the right and down, by steps. Zero for both goes back to the character.
    ScrollMap(i8, i8),
    /// Each step shows everything twice as large, or half when it is negative.
    ZoomMap(i8),
    ShowFloor(u8),
    /// Answers the window that writes a mark on the map. False gives up.
    KeepMark(bool),
    /// Loots the corpses around the character.
    LootNearby,
    /// What was pressed in the window that says where the loot goes.
    Loot(LootStep),
    Analyser(AnalyserStep),
    /// Ends the talks with NPCs.
    LeaveNpcs,
    /// Something of the shop, by its number and what it is full of.
    LookInShop(u16, u8),
    /// Opens the window with everything about it.
    InspectInShop(u16, u8),
    /// Something of the trade with a player, by its place from zero.
    LookInTrade {
        is_theirs: bool,
        place: u8,
    },
    /// Opens the window with everything about it.
    InspectInTrade {
        is_theirs: bool,
        place: u8,
    },
    AcceptTrade,
    RejectTrade,
    /// Answers the window that asks before a container goes empty to the stash.
    AnswerStow(bool),
    /// Takes something out of the stash. Without `asks`, how many is only asked when no key says it.
    TakeOut {
        id: u16,
        asks: bool,
    },
    /// Opens the search in the locker, or brings it up to date.
    OpenSearch,
    /// Shows where the thing that is chosen is.
    Search,
    /// Takes what the search shows.
    TakeFound,
    /// Accepts the offer that is chosen, to sell or to buy, as the window of the market says.
    AcceptOffer {
        sells: bool,
    },
    /// Sends what was written in the window of a paper.
    WriteText,
    /// Makes the offer that the window of the market describes.
    MakeOffer,
    /// Takes back the own offer that is chosen.
    CancelOffer {
        sells: bool,
    },
    Buy {
        ware: (u16, u8),
        amount: u16,
        ignores_capacity: bool,
        in_bags: bool,
    },
    Sell {
        ware: (u16, u8),
        amount: u16,
        keeps_worn: bool,
    },
}

/// What was asked of the analysers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalyserStep {
    Reset(Analyser),
    /// The greatest hit and the greatest healing that the character ever did.
    ForgetRecords,
    /// Writes the hunt to a file.
    SaveHunt {
        as_json: bool,
    },
    ResetParty,
    /// Whether the prices of the leader count in the hunt of the party, and not the ones of the market.
    PriceByLeader(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Analyser {
    Hunt,
    Loot,
    Supplies,
    /// The damage and the healing that the character does.
    Impact,
    Received,
    Experience,
}

const ANALYSERS: [(&str, Analyser); 6] = [
    ("hunt", Analyser::Hunt),
    ("loot", Analyser::Loot),
    ("supplies", Analyser::Supplies),
    ("impact", Analyser::Impact),
    ("received", Analyser::Received),
    ("experience", Analyser::Experience),
];

/// What belongs to the analysers. The files of a hunt are only for the windows of the client.
fn add_analysers(
    lua: &Lua,
    game: &mlua::Table,
    act: &(impl Fn(GameCommand) -> mlua::Result<()> + Clone + 'static),
    is_client: bool,
) -> mlua::Result<()> {
    let run = act.clone();
    let reset = move |_: &Lua, name: String| {
        let known = ANALYSERS.iter().find(|(known, _)| *known == name);
        let (_, analyser) = known.ok_or_else(|| {
            let names: Vec<_> = ANALYSERS.iter().map(|(name, _)| *name).collect();
            mlua::Error::runtime(format!("the analysers are {}", names.join(", ")))
        })?;
        run(GameCommand::Analyser(AnalyserStep::Reset(*analyser)))
    };
    game.set("reset_analyser", lua.create_function(reset)?)?;
    let plain = [("forget_records", AnalyserStep::ForgetRecords), ("reset_party_hunt", AnalyserStep::ResetParty)];
    for (name, step) in plain {
        let run = act.clone();
        game.set(name, lua.create_function(move |_, _: mlua::MultiValue| run(GameCommand::Analyser(step)))?)?;
    }
    let run = act.clone();
    let price = move |_: &Lua, by_leader: bool| run(GameCommand::Analyser(AnalyserStep::PriceByLeader(by_leader)));
    game.set("price_by_leader", lua.create_function(price)?)?;
    if is_client {
        let run = act.clone();
        let save = move |_: &Lua, as_json: bool| run(GameCommand::Analyser(AnalyserStep::SaveHunt { as_json }));
        game.set("save_hunt", lua.create_function(save)?)?;
    }
    Ok(())
}

/// The kinds are told by their numbers. A container is for what is looted or, with `obtains`, for what is taken from
/// the stash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LootStep {
    /// Lets the player point at the container.
    Choose {
        kind: u8,
        obtains: bool,
    },
    Forget {
        kind: u8,
        obtains: bool,
    },
    Open {
        kind: u8,
        obtains: bool,
    },
    /// Lets the player point at what goes to the list.
    Add,
    Remove(u16),
    /// Takes everything out of the list.
    Clear,
}

/// The number is the one of the kind or of the thing.
fn loot_step(name: &str, number: Option<u16>, side: Option<&str>) -> mlua::Result<LootStep> {
    let wrong = |what: &str| mlua::Error::runtime(format!("the loot needs {what}"));
    let number = || number.ok_or_else(|| wrong("a number"));
    let kind = || u8::try_from(number()?).map_err(|_| wrong("a kind up to 255"));
    let obtains = || match side {
        Some("loot") => Ok(false),
        Some("obtain") => Ok(true),
        _ => Err(wrong("a side, which is loot or obtain")),
    };
    Ok(match name {
        "choose" => LootStep::Choose { kind: kind()?, obtains: obtains()? },
        "forget" => LootStep::Forget { kind: kind()?, obtains: obtains()? },
        "open" => LootStep::Open { kind: kind()?, obtains: obtains()? },
        "add" => LootStep::Add,
        "remove" => LootStep::Remove(number()?),
        "clear" => LootStep::Clear,
        _ => return Err(wrong("choose, forget, open, add, remove or clear")),
    })
}

/// What is done with the row that is chosen, or with the preset. Names and rows are in the data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyStep {
    /// The first or the second, from zero.
    EditKey(u8),
    EditAction,
    NewSpell,
    NewObject,
    NewText,
    AddPreset,
    CopyPreset,
    RenamePreset,
    RemovePreset,
    Keep,
    /// Goes back to what there was at the last `Keep`.
    Restore,
    Reset,
}

const STEPS: [(&str, HotkeyStep); 13] = [
    ("edit-first", HotkeyStep::EditKey(0)),
    ("edit-second", HotkeyStep::EditKey(1)),
    ("edit-action", HotkeyStep::EditAction),
    ("new-spell", HotkeyStep::NewSpell),
    ("new-object", HotkeyStep::NewObject),
    ("new-text", HotkeyStep::NewText),
    ("add", HotkeyStep::AddPreset),
    ("copy", HotkeyStep::CopyPreset),
    ("rename", HotkeyStep::RenamePreset),
    ("remove", HotkeyStep::RemovePreset),
    ("keep", HotkeyStep::Keep),
    ("restore", HotkeyStep::Restore),
    ("reset", HotkeyStep::Reset),
];

/// What was pressed in one of the windows of the action bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Ok,
    /// As `Ok`, but the window stays.
    Apply,
    Clear,
    Cancel,
}

impl Answer {
    fn named(name: &str) -> mlua::Result<Self> {
        Ok(match name {
            "ok" => Self::Ok,
            "apply" => Self::Apply,
            "clear" => Self::Clear,
            "cancel" => Self::Cancel,
            _ => return Err(mlua::Error::runtime("an answer is ok, apply, clear or cancel")),
        })
    }
}

/// How what is in a container can be put in order. Each one is also known backwards, by the next number.
const ORDERS: [&str; 4] = ["name", "weight", "time", "amount"];

/// How a character fights against players, by the number of each one.
pub const MODES: [&str; 4] = ["dove", "white-hand", "yellow-hand", "red-fist"];

/// `name`, or `-name` for backwards.
fn order(name: &str) -> mlua::Result<u8> {
    let (name, backwards) = name.strip_prefix('-').map_or((name, 0), |name| (name, 1));
    let known = (0..).step_by(2).zip(ORDERS).find(|(_, known)| *known == name);
    known.map(|(number, _): (u8, _)| number + backwards).ok_or_else(|| {
        mlua::Error::runtime(format!("a container is put in order by {}, or '-name' for backwards", ORDERS.join(", ")))
    })
}

pub fn add_functions(
    lua: &Lua,
    command: &(impl Fn(Command) -> mlua::Result<()> + Clone + 'static),
    access: &Access,
    turn: &Turn,
) -> mlua::Result<()> {
    let game = lua.create_table()?;
    let act = {
        let (send, known, turn) = (command.clone(), access.clone(), turn.clone());
        move |command| {
            turn.take(&known, Permission::ActPlayer)?;
            send(Command::Game(command))
        }
    };
    // It is given to `on` as it is, so what comes with the event is ignored.
    let run = act.clone();
    game.set("stop", lua.create_function(move |_, _: mlua::MultiValue| run(GameCommand::Stop))?)?;
    let run = act.clone();
    game.set("open_parent", lua.create_function(move |_, window: u8| run(GameCommand::OpenParent(window)))?)?;
    let run = act.clone();
    let turn_page = move |_: &Lua, (window, page): (u8, u16)| run(GameCommand::TurnPage { window, page });
    game.set("turn_page", lua.create_function(turn_page)?)?;
    let run = act.clone();
    let filter = move |_: &Lua, (window, filter): (u8, u8)| run(GameCommand::Filter { window, filter });
    game.set("filter_container", lua.create_function(filter)?)?;
    let run = act.clone();
    let sort = move |_: &Lua, (window, by, containers_first, nested): (u8, String, Option<bool>, Option<bool>)| {
        let (containers_first, nested) = (containers_first.unwrap_or_default(), nested.unwrap_or_default());
        run(GameCommand::Sort { window, by: order(&by)?, containers_first, nested })
    };
    game.set("sort_container", lua.create_function(sort)?)?;
    let run = act.clone();
    game.set("attack", lua.create_function(move |_, id: Option<u32>| run(GameCommand::Attack(id.unwrap_or(0))))?)?;
    let run = act.clone();
    game.set("follow", lua.create_function(move |_, id: Option<u32>| run(GameCommand::Follow(id.unwrap_or(0))))?)?;
    type WithSomeone = (&'static str, fn(u32) -> GameCommand);
    let with_someone: [WithSomeone; 5] = [
        ("invite_to_party", GameCommand::InviteToParty),
        ("join_party", GameCommand::JoinParty),
        ("revoke_invitation", GameCommand::RevokeInvitation),
        ("pass_leadership", GameCommand::PassLeadership),
        ("join_fight", GameCommand::JoinFight),
    ];
    for (name, command) in with_someone {
        let run = act.clone();
        game.set(name, lua.create_function(move |_, id: u32| run(command(id)))?)?;
    }
    let run = act.clone();
    game.set("leave_party", lua.create_function(move |_, _: mlua::MultiValue| run(GameCommand::LeaveParty))?)?;
    let run = act.clone();
    game.set("show_blessings", lua.create_function(move |_, _: mlua::MultiValue| run(GameCommand::AskBlessings))?)?;
    let run = act.clone();
    let share = move |_: &Lua, shares: bool| run(GameCommand::ShareExperience(shares));
    game.set("share_experience", lua.create_function(share)?)?;
    let run = act.clone();
    game.set("chase", lua.create_function(move |_, chases: bool| run(GameCommand::Chase(chases)))?)?;
    let run = act.clone();
    game.set("fight_safely", lua.create_function(move |_, is_secure: bool| run(GameCommand::Secure(is_secure)))?)?;
    let run = act.clone();
    let fight_as = move |_: &Lua, name: String| {
        let mode = (0..).zip(MODES).find(|(_, known)| *known == name).map(|(number, _): (u8, _)| number);
        run(GameCommand::FightAs(
            mode.ok_or_else(|| mlua::Error::runtime(format!("a character fights as {}", MODES.join(", "))))?,
        ))
    };
    game.set("fight_as", lua.create_function(fight_as)?)?;
    let run = act.clone();
    game.set("scroll_map", lua.create_function(move |_, (x, y): (i8, i8)| run(GameCommand::ScrollMap(x, y)))?)?;
    let run = act.clone();
    game.set("zoom_map", lua.create_function(move |_, steps: i8| run(GameCommand::ZoomMap(steps)))?)?;
    let run = act.clone();
    game.set("show_floor", lua.create_function(move |_, floor: u8| run(GameCommand::ShowFloor(floor)))?)?;
    let run = act.clone();
    game.set("loot_nearby", lua.create_function(move |_, _: mlua::MultiValue| run(GameCommand::LootNearby))?)?;
    add_analysers(lua, &game, &act, matches!(access, Access::Client(_)))?;
    trade::add_functions(lua, &game, &act, matches!(access, Access::Client(_)))?;
    let distribute = move |_: &Lua, (window, nested): (u8, Option<bool>)| {
        act(GameCommand::Distribute { window, nested: nested.unwrap_or_default() })
    };
    game.set("distribute_container", lua.create_function(distribute)?)?;
    // The window is of the client.
    if matches!(access, Access::Client(_)) {
        let send = command.clone();
        let choose = move |_: &Lua, agrees: bool| send(Command::Game(GameCommand::ChooseAmount(agrees)));
        game.set("choose_amount", lua.create_function(choose)?)?;
        let send = command.clone();
        let assign = move |_: &Lua, name: String| send(Command::Game(GameCommand::Assign(Answer::named(&name)?)));
        game.set("assign", lua.create_function(assign)?)?;
        let send = command.clone();
        let keep = move |_: &Lua, agrees: bool| send(Command::Game(GameCommand::KeepMark(agrees)));
        game.set("keep_mark", lua.create_function(keep)?)?;
        let send = command.clone();
        let point = move |_: &Lua, _: mlua::MultiValue| send(Command::Game(GameCommand::ChooseObject));
        game.set("choose_object", lua.create_function(point)?)?;
        let send = command.clone();
        let clear = move |_: &Lua, bar: u8| send(Command::Game(GameCommand::ClearBar(bar)));
        game.set("clear_bar", lua.create_function(clear)?)?;
        let send = command.clone();
        let change = move |_: &Lua, name: String| {
            let step = STEPS.iter().find(|(known, _)| *known == name).map(|(_, step)| *step);
            let step = step.ok_or_else(|| mlua::Error::runtime(format!("the hotkeys have nothing called '{name}'")))?;
            send(Command::Game(GameCommand::Hotkeys(step)))
        };
        game.set("change_hotkeys", lua.create_function(change)?)?;
        let send = command.clone();
        let change = move |_: &Lua, (name, number, side): (String, Option<u16>, Option<String>)| {
            send(Command::Game(GameCommand::Loot(loot_step(&name, number, side.as_deref())?)))
        };
        game.set("change_loot", lua.create_function(change)?)?;
    }
    lua.globals().set("game", game)
}
