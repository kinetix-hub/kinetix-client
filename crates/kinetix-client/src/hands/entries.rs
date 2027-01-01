// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The menu of a thing, with the entries of the official client that already work, in its order.

use std::collections::BTreeSet;

use arboard::Clipboard;
use kinetix_assets::Flags;
use kinetix_core::ItemParts;
use kinetix_protocol::{Kind, Order};
use kinetix_script::entry_of;
use kinetix_ui::{Interface, Value};

use super::{Found, Place, Reach};
use crate::party;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Look(Found),
    LookAt(u32),
    /// Attacks it or says hello. Again, it stops.
    Meet(u32),
    Follow(u32),
    /// Opens a tab to talk with this player.
    Message(String),
    Use(Found),
    /// Opens it in another window.
    OpenApart(Found),
    /// Takes it to the container that this one is in.
    MoveUp(Found),
    Rotate(Found),
    /// Waits for the player to point at who it is offered to.
    Trade(Found),
    Pack(Found),
    /// Takes only this.
    Loot(Found),
    LootCorpse(Found),
    CollectReward(Found),
    /// Puts it in the loot list, or takes it from there.
    List(u16),
    /// Opens the window that says where the loot goes.
    ManageLoot,
    Copy(String),
    /// Only asks the server for this.
    Ask(Order),
}

/// What each entry does, and the entries themselves. Lines between them have a place in both.
pub fn of(
    place: Place,
    reach: &Reach<'_>,
    preset: &str,
    listed: &BTreeSet<u16>,
    interface: &Interface,
) -> (Vec<Act>, Vec<Value>) {
    let mut entries = List { acts: Vec::new(), entries: Vec::new(), interface };
    // The classic way has no keys for these.
    let key = |name: &'static str| if preset == "classic" { "" } else { name };
    if let Some(found) = reach.to_look(place) {
        entries.add("look", key("(Shift)"), Act::Look(found));
    } else if let Place::Listed(creature) = place {
        entries.add("look", key("(Shift)"), Act::LookAt(creature));
    }
    if let Some((found, object)) = reach.to_use(place).and_then(|found| Some((found, reach.object(found)?))) {
        let has = |flag| object.flags.has(flag);
        if object.parts.has(ItemParts::CONTAINER) {
            entries.add("open", key("(Ctrl)"), Act::Use(found));
            if matches!(place, Place::Inside(..)) {
                entries.add("open-apart", "", Act::OpenApart(found));
            }
        } else if has(Flags::USED_WITH) {
            entries.add("use-with", key("(Ctrl)"), Act::Use(found));
        } else if has(Flags::USABLE) || has(Flags::FORCED_USE) {
            entries.add("use", key("(Ctrl)"), Act::Use(found));
        }
        if has(Flags::ROTATES) {
            entries.add("rotate", "", Act::Rotate(found));
        }
        if has(Flags::PACKS) {
            entries.add("wrap", "", Act::Pack(found));
        }
        if has(Flags::UNPACKS) {
            entries.add("unwrap", "", Act::Pack(found));
        }
    }
    // ASSUMED(15.40): where it is among the others.
    if let Some(found) = reach.to_use(place)
        && reach.object(found).is_some_and(|object| object.flags.has(Flags::TAKEN))
    {
        entries.separate();
        entries.add("trade", "", Act::Trade(found));
    }
    if let Place::Inside(container, slot) = place
        && reach.state.containers().get(container).is_some_and(|container| container.has_parent)
        && let Some(found) = reach.inside(container, slot)
    {
        entries.add("move-up", "", Act::MoveUp(found));
    }
    add_loot(&mut entries, place, reach, preset, listed);
    if let Some(id) = reach.someone(place)
        && let Some(creature) = reach.state.creatures().get(id)
    {
        entries.separate();
        let meet = match creature.kind {
            Kind::Npc => "talk",
            _ if reach.fight.attacked() == Some(id) => "stop-attack",
            _ => "attack",
        };
        entries.add(meet, key("(Alt)"), Act::Meet(id));
        let follow = if reach.fight.followed() == Some(id) { "stop-follow" } else { "follow" };
        entries.add(follow, "", Act::Follow(id));
        if matches!(creature.kind, Kind::Player(_)) {
            let text = interface.translate("context-menu.message-to", &[("name", creature.name.as_str().into())]);
            entries.add_text(&text, "", Act::Message(creature.name.clone()));
        }
    }
    if let Some((id, creature)) = reach.anyone(place).and_then(|id| Some((id, reach.state.creatures().get(id)?))) {
        if reach.someone(place).is_none() {
            entries.separate();
        }
        for (name, order) in party::choices(reach.state, id) {
            let name = format!("context-menu.{name}");
            let text = interface.translate(&name, &[("name", creature.name.as_str().into())]);
            entries.add_text(&text, "", Act::Ask(order));
        }
        entries.separate();
        entries.add("copy-name", "", Act::Copy(creature.name.clone()));
    }
    entries.entries.pop_if(|last| last.get("separator").is_some());
    (entries.acts, entries.entries)
}

// ASSUMED(15.40): where these are, and that they are apart from the others. The words are of the official client; the
// last one is not, because its window opens from others that are not here yet.
fn add_loot(entries: &mut List<'_>, place: Place, reach: &Reach<'_>, preset: &str, listed: &BTreeSet<u16>) {
    let Some(found) = reach.to_use(place) else { return };
    let Some(object) = reach.object(found) else { return };
    let (is_corpse, is_taken) = (reach.is_corpse(found), object.flags.has(Flags::TAKEN));
    let is_on_map = matches!(place, Place::Tile(_));
    entries.separate();
    if is_corpse && is_on_map {
        entries.add("loot-corpse", if preset == "smart" { "(Alt)" } else { "" }, Act::LootCorpse(found));
    } else if reach.is_in_corpse(place) {
        entries.add("loot", "", Act::Loot(found));
    } else if reach.is_reward_chest(found) {
        entries.add("collect-all", "", Act::CollectReward(found));
    }
    if is_taken && !is_corpse {
        let name = if listed.contains(&found.target.id) { "unlist-loot" } else { "list-loot" };
        entries.add(name, "", Act::List(found.target.id));
        if object.parts.has(ItemParts::CONTAINER) {
            entries.add("manage-loot", "", Act::ManageLoot);
        }
    }
}

pub fn copy(name: String) {
    if let Err(error) = Clipboard::new().and_then(|mut clipboard| clipboard.set_text(name)) {
        eprintln!("the name could not be copied: {error}");
    }
}

struct List<'a> {
    acts: Vec<Act>,
    entries: Vec<Value>,
    interface: &'a Interface,
}

impl List<'_> {
    fn add(&mut self, name: &str, shortcut: &str, act: Act) {
        let text = self.interface.translate(&format!("context-menu.{name}"), &[]);
        self.add_text(&text, shortcut, act);
    }

    fn add_text(&mut self, text: &str, shortcut: &str, act: Act) {
        self.entries.push(entry_of(&self.acts.len().to_string(), text, shortcut, None, false));
        self.acts.push(act);
    }

    fn separate(&mut self) {
        // Never two together.
        if self.entries.last().is_some_and(|last| last.get("separator").is_none()) {
            self.entries.push(Value::map([("separator", Value::Bool(true))]));
        }
    }
}
