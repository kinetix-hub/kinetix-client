// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a script can reach. Ours can do everything; the one of an addon, what is its own and what the player allowed.

use std::cell::Cell;
use std::rc::Rc;

use mlua::Error;

/// How an addon calls its own part of the data.
const OWN: &str = "own";
/// What every addon can read.
const FREE: &str = "client";
/// What the player typed and no script can read, such as the password.
const SECRET: &str = "secret";
/// About how much an addon can have in the data, in bytes.
pub const MOST_OWN: usize = 256 * 1024;

/// What an addon can only do if the player agrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Permission {
    ReadPlayer,
    ReadChat,
    ActChat,
    ActPlayer,
}

impl Permission {
    pub const ALL: [Self; 4] = [Self::ReadPlayer, Self::ReadChat, Self::ActChat, Self::ActPlayer];

    /// As it is written in `addon.toml`.
    pub fn name(self) -> &'static str {
        match self {
            Self::ReadPlayer => "read.player",
            Self::ReadChat => "read.chat",
            Self::ActChat => "act.chat",
            Self::ActPlayer => "act.player",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|permission| permission.name() == name)
    }

    /// The parts of the data it opens.
    pub fn reads(self) -> &'static [&'static str] {
        match self {
            Self::ReadPlayer => &[
                "player",
                "inventory",
                "containers",
                "battle",
                "fight",
                "minimap",
                "pvp",
                "shop",
                "player-trade",
                "stash",
                "locker",
                "market",
                "store",
                "blessings",
                "guild",
                "quests",
                "quest-tracker",
                "cyclopedia",
                "bestiary-tracker",
                "bosstiary-tracker",
                "boss-cooldowns",
                "boss-difficulty",
                "prey",
                "kill-tracker",
                "task-board",
                "imbuing",
                "imbuement-tracker",
                "forge",
                "forge-result",
                "proficiency",
                "proficiency-question",
                "rewards",
                "reward-calendar",
                "reward-question",
                "perk-shape",
                "perk-reshape",
                "perk-options",
                "highscores",
                "vips",
                "wheel",
                "wheel-question",
                "wheel-preset",
                "analysers",
                "bot",
            ],
            Self::ReadChat => &["chat", "messages", "npc"],
            Self::ActChat | Self::ActPlayer => &[],
        }
    }
}

/// What one addon was given.
#[derive(Debug, Clone)]
pub struct Grant {
    pub id: String,
    pub windows: Vec<String>,
    pub permissions: Vec<Permission>,
}

#[derive(Clone)]
pub enum Access {
    /// Of the client itself, with the parts of the data it can change. What comes from the server is never one of them.
    Client(&'static [&'static str]),
    Addon(Grant),
}

impl Access {
    pub fn readable(&self, path: &str) -> mlua::Result<String> {
        let area = area(path);
        match self {
            Self::Client(_) if area == SECRET => Err(Error::runtime(format!("'{path}' cannot be read"))),
            Self::Client(_) => Ok(path.to_owned()),
            Self::Addon(grant) if area == OWN => Ok(grant.place(path)),
            Self::Addon(_) if area == FREE => Ok(path.to_owned()),
            Self::Addon(grant) => {
                let opens = |permission: &Permission| permission.reads().contains(&area);
                if grant.permissions.iter().any(opens) {
                    return Ok(path.to_owned());
                }
                let needed = Permission::ALL.into_iter().find(opens).map(Permission::name);
                let reason = needed.map_or("no addon can read it".to_owned(), |name| format!("needs '{name}'"));
                Err(Error::runtime(format!("'{path}' cannot be read: {reason}")))
            }
        }
    }

    pub fn writable(&self, path: &str) -> mlua::Result<String> {
        match self {
            Self::Client(areas) if areas.contains(&area(path)) => Ok(path.to_owned()),
            Self::Addon(grant) if area(path) == OWN => Ok(grant.place(path)),
            _ => Err(Error::runtime(format!("'{path}' can only be read"))),
        }
    }

    /// Where everything of the addon is. `None` for the client, which has no limit.
    pub fn own(&self) -> Option<String> {
        match self {
            Self::Client(_) => None,
            Self::Addon(grant) => Some(grant.place(OWN)),
        }
    }

    pub fn window(&self, id: &str) -> mlua::Result<()> {
        match self {
            Self::Addon(grant) if !grant.windows.iter().any(|own| own == id) => {
                Err(Error::runtime(format!("the addon has no window '{id}'")))
            }
            _ => Ok(()),
        }
    }
}

impl Grant {
    fn place(&self, path: &str) -> String {
        path.replacen(OWN, &format!("addons.{}", self.id), 1)
    }
}

fn area(path: &str) -> &str {
    path.split('.').next().unwrap_or_default()
}

/// Whether the player has just pressed something that this script answers to. An addon acts once for each press, and
/// never by itself.
#[derive(Clone, Default)]
pub struct Turn(Rc<Cell<bool>>);

impl Turn {
    pub fn set(&self, on: bool) {
        self.0.set(on);
    }

    /// Fails when nothing was pressed, or when it was already used.
    pub fn take(&self, access: &Access, needed: Permission) -> mlua::Result<()> {
        let Access::Addon(grant) = access else { return Ok(()) };
        if !grant.permissions.contains(&needed) {
            return Err(Error::runtime(format!("needs the permission '{}'", needed.name())));
        }
        if self.0.replace(false) {
            return Ok(());
        }
        Err(Error::runtime("an addon only acts once for each key or click of the player"))
    }
}
