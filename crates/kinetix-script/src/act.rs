// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! `game`: what scripts can make the character do.

use mlua::Lua;

use crate::access::{Access, Permission, Turn};
use crate::script::Command;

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
    /// Moves the small map to the right and down, by steps. Zero for both goes back to the character.
    ScrollMap(i8, i8),
    /// Each step shows everything twice as large, or half when it is negative.
    ZoomMap(i8),
    ShowFloor(u8),
    /// Answers the window that writes a mark on the map. False gives up.
    KeepMark(bool),
}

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
    }
    lua.globals().set("game", game)
}
