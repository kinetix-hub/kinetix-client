// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What scripts can do in a talk with an NPC, in a trade with a player, at the stash and with a paper.

use mlua::{Lua, Table};

use crate::act::GameCommand;

/// In one deal.
const MOST: u16 = 10_000;

/// Adds to `game`. What the last argument says is off when it is left out.
pub fn add_functions(
    lua: &Lua,
    game: &Table,
    act: &(impl Fn(GameCommand) -> mlua::Result<()> + Clone + 'static),
    is_client: bool,
) -> mlua::Result<()> {
    let run = act.clone();
    game.set("leave_npcs", lua.create_function(move |_, _: mlua::MultiValue| run(GameCommand::LeaveNpcs))?)?;
    let run = act.clone();
    game.set("reject_trade", lua.create_function(move |_, _: mlua::MultiValue| run(GameCommand::RejectTrade))?)?;
    if is_client {
        // What an addon could give away with one click of the player would not come back.
        let run = act.clone();
        game.set("accept_trade", lua.create_function(move |_, _: mlua::MultiValue| run(GameCommand::AcceptTrade))?)?;
    }
    if is_client {
        add_storage(lua, game, act)?;
    }
    for (name, is_close) in [("look_in_trade", false), ("inspect_in_trade", true)] {
        let run = act.clone();
        let look = move |_: &Lua, (is_theirs, place): (bool, u8)| {
            let place = place.checked_sub(1).ok_or_else(|| mlua::Error::runtime("the things are counted from 1"))?;
            run(if is_close {
                GameCommand::InspectInTrade { is_theirs, place }
            } else {
                GameCommand::LookInTrade { is_theirs, place }
            })
        };
        game.set(name, lua.create_function(look)?)?;
    }
    for (name, command) in [
        ("look_in_shop", GameCommand::LookInShop as fn(u16, u8) -> GameCommand),
        ("inspect_in_shop", GameCommand::InspectInShop),
    ] {
        let run = act.clone();
        let look = move |_: &Lua, (item, fluid): (u16, Option<u8>)| run(command(item, fluid.unwrap_or_default()));
        game.set(name, lua.create_function(look)?)?;
    }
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

/// The stash, the search in the locker, the market and what is written, which have windows of the client.
fn add_storage(
    lua: &Lua,
    game: &Table,
    act: &(impl Fn(GameCommand) -> mlua::Result<()> + Clone + 'static),
) -> mlua::Result<()> {
    let run = act.clone();
    game.set("answer_stow", lua.create_function(move |_, agrees: bool| run(GameCommand::AnswerStow(agrees)))?)?;
    let run = act.clone();
    let take = move |_: &Lua, (id, asks): (u16, Option<bool>)| {
        run(GameCommand::TakeOut { id, asks: asks.unwrap_or_default() })
    };
    game.set("take_from_stash", lua.create_function(take)?)?;
    let plain = [
        ("open_search", GameCommand::OpenSearch),
        ("search_locker", GameCommand::Search),
        ("take_found", GameCommand::TakeFound),
        ("write_text", GameCommand::WriteText),
        ("make_offer", GameCommand::MakeOffer),
        ("accept_sell_offer", GameCommand::AcceptOffer { sells: true }),
        ("accept_buy_offer", GameCommand::AcceptOffer { sells: false }),
        ("cancel_sell_offer", GameCommand::CancelOffer { sells: true }),
        ("cancel_buy_offer", GameCommand::CancelOffer { sells: false }),
    ];
    for (name, command) in plain {
        let run = act.clone();
        game.set(name, lua.create_function(move |_, _: mlua::MultiValue| run(command))?)?;
    }
    Ok(())
}
