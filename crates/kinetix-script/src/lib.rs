// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Runs the Luau scripts of windows and addons. Each script has its own memory and time, so that one with a mistake
//! never stops the others or the client.

mod access;
mod act;
mod chat;
mod convert;
mod menu;
mod script;
mod trade;

pub use access::{Access, Grant, Permission};
pub use act::{Analyser, AnalyserStep, Answer, GameCommand, HotkeyStep, LootStep, MODES};
pub use chat::ChatCommand;
pub use menu::{entry_of, separator};
pub use script::{Command, Limits, Script, ScriptError};
