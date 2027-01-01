// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What scripts can do in a talk with an NPC: trade, look at what is traded and leave.

use mlua::{Lua, Table};

use crate::act::GameCommand;

/// In one deal.
const MOST: u16 = 10_000;

/// Adds to `game`. What the last argument says is off when it is left out.
pub fn add_functions(
    lua: &Lua,
    game: &Table,
    act: &(impl Fn(GameCommand) -> mlua::Result<()> + Clone + 'static),
) -> mlua::Result<()> {
    let run = act.clone();
    game.set("leave_npcs", lua.create_function(move |_, _: mlua::MultiValue| run(GameCommand::LeaveNpcs))?)?;
    let run = act.clone();
    let look =
        move |_: &Lua, (item, fluid): (u16, Option<u8>)| run(GameCommand::LookInShop(item, fluid.unwrap_or_default()));
    game.set("look_in_shop", lua.create_function(look)?)?;
    for (name, is_buying) in [("buy", true), ("sell", false)] {
        let run = act.clone();
        let deal = move |_: &Lua, (item, amount, how): (u16, u16, Option<Table>)| {
            if !(1..=MOST).contains(&amount) {
                return Err(mlua::Error::runtime(format!("a deal is of 1 to {MOST}")));
            }
            let is = |name: &str| how.as_ref().map_or(Ok(None), |how| how.get::<Option<bool>>(name));
            let is = |name: &str| is(name).map(Option::unwrap_or_default);
            let fluid = how.as_ref().map_or(Ok(None), |how| how.get::<Option<u8>>("fluid"))?;
            let ware = (item, fluid.unwrap_or_default());
            run(if is_buying {
                let (ignores_capacity, in_bags) = (is("ignores_capacity")?, is("in_bags")?);
                GameCommand::Buy { ware, amount, ignores_capacity, in_bags }
            } else {
                GameCommand::Sell { ware, amount, keeps_worn: is("keeps_worn")? }
            })
        };
        game.set(name, lua.create_function(deal)?)?;
    }
    Ok(())
}
