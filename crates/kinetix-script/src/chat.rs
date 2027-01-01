// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! `chat`: what scripts can do with the chat. What was said is in the data, at `chat`.

use mlua::Lua;

use crate::access::{Access, Permission, Turn};
use crate::script::Command;

/// What a script asks about the chat. Tabs are known by the `id` they have in the data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatCommand {
    /// Says something in the tab that is shown. The voice only matters around the character.
    Say {
        text: String,
        voice: String,
    },
    Show(String),
    ShowNext,
    ShowPrevious,
    Close(String),
    /// Takes away what was written in a tab.
    Clear(String),
    /// Asks the server which channels there are; they come in the window that opens them.
    AskChannels,
    OpenChannel(u16),
    /// Opens a tab to talk with one player, if the server knows the name.
    OpenPrivate(String),
    /// Asks the server for the message of the guild, which comes in a window to be written.
    EditGuildMessage,
    /// Answers the NPCs that the character talks with.
    SayToNpcs(String),
}

pub fn add_functions(
    lua: &Lua,
    command: &(impl Fn(Command) -> mlua::Result<()> + Clone + 'static),
    access: &Access,
    turn: &Turn,
) -> mlua::Result<()> {
    let (command, access, turn) = (command.clone(), access.clone(), turn.clone());
    let command = move |given| {
        turn.take(&access, Permission::ActChat)?;
        command(given)
    };
    let ask = |given: ChatCommand, command: &dyn Fn(Command) -> mlua::Result<()>| command(Command::Chat(given));
    let chat = lua.create_table()?;
    let say = command.clone();
    chat.set(
        "say",
        lua.create_function(move |_, (text, voice): (String, Option<String>)| {
            ask(ChatCommand::Say { text, voice: voice.unwrap_or_default() }, &say)
        })?,
    )?;
    // They are given to `on` as they are, so what comes with the event is ignored.
    for (name, made) in [
        ("show_next", ChatCommand::ShowNext),
        ("show_previous", ChatCommand::ShowPrevious),
        ("ask_channels", ChatCommand::AskChannels),
        ("edit_guild_message", ChatCommand::EditGuildMessage),
    ] {
        let command = command.clone();
        chat.set(name, lua.create_function(move |_, _: mlua::MultiValue| ask(made.clone(), &command))?)?;
    }
    for (name, make) in [
        ("show", ChatCommand::Show as fn(String) -> ChatCommand),
        ("close", ChatCommand::Close as fn(String) -> ChatCommand),
        ("clear", ChatCommand::Clear as fn(String) -> ChatCommand),
        ("open_private", ChatCommand::OpenPrivate as fn(String) -> ChatCommand),
        ("say_to_npcs", ChatCommand::SayToNpcs as fn(String) -> ChatCommand),
    ] {
        let command = command.clone();
        chat.set(name, lua.create_function(move |_, given: String| ask(make(given), &command))?)?;
    }
    let open = command.clone();
    chat.set("open_channel", lua.create_function(move |_, number: u16| ask(ChatCommand::OpenChannel(number), &open))?)?;
    lua.globals().set("chat", chat)
}
