// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The menu of a thing, with the entries of the official client that already work, in its order.

use std::collections::BTreeSet;

use arboard::Clipboard;
use kinetix_assets::Flags;
use kinetix_core::ItemParts;
use kinetix_protocol::{Closeness, InspectRequest, Kind, OfferPage, Order, Stow, VipRequest, WardrobeRequest};
use kinetix_script::entry_of;
use kinetix_state::State;
use kinetix_ui::{Interface, Value};

use super::{Found, Place, Reach};
use crate::party;
use crate::wares::has_tier;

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
    /// Opens what something that was found is in.
    OpenParent {
        in_inbox: bool,
        place: u8,
    },
    /// Puts it in the stash, after it is asked how many.
    Stow(Found),
    StowContents(Found),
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
    /// Opens its page of the Cyclopedia.
    Explain(u16),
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
    lets_everyone: bool,
    interface: &Interface,
) -> (Vec<Act>, Vec<Value>) {
    let mut entries = List { acts: Vec::new(), entries: Vec::new(), interface };
    // The classic way has no keys for these.
    let key = |name: &'static str| if preset == "classic" { "" } else { name };
    if let Some(found) = reach.to_look(place) {
        entries.add("look", key("(Shift)"), Act::Look(found));
        let page = reach.files.trade(found.target.id).page;
        let is_kept = reach.object(found).is_some_and(|it| it.flags.has(Flags::TAKEN) && !it.flags.has(Flags::FIXED));
        if found.creature.is_none() && is_kept {
            entries.add("inspect", "", Act::Ask(Order::LookCloserAt(found.target.spot)));
            if page > 0 {
                // ASSUMED(15.40): right after this one.
                entries.add("cyclopedia", "", Act::Explain(page));
            }
        }
    } else if let Place::Listed(creature) = place {
        entries.add("look", key("(Shift)"), Act::LookAt(creature));
    }
    add_things(&mut entries, place, reach, preset, listed);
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
            if !reach.state.vips().is_listed(&creature.name) {
                let text = interface.translate("context-menu.add-vip", &[("name", creature.name.as_str().into())]);
                entries.add_text(&text, "", Act::Ask(Order::Vip(VipRequest::Add(creature.name.clone()))));
            }
        }
    }
    if let Some((id, creature)) = reach.anyone(place).and_then(|id| Some((id, reach.state.creatures().get(id)?))) {
        if reach.someone(place).is_none() {
            entries.separate();
        }
        for (name, order) in look_choices(reach.state, id)
            .into_iter()
            .chain(party::choices(reach.state, id))
            .chain(inspect_choices(reach.state, id, lets_everyone))
        {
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

/// What the player does about its own looks.
// ASSUMED(15.40): before the ones of the party.
pub(super) fn look_choices(state: &State, id: u32) -> Vec<(&'static str, Order)> {
    let is_own = state.greeting().is_some_and(|greeting| greeting.player == id);
    let Some(own) = state.creatures().get(id).filter(|_| is_own) else { return Vec::new() };
    let rides = own.outfit.mount != 0;
    let ride = if rides { "dismount" } else { "mount" };
    vec![("customise", Order::Wardrobe(WardrobeRequest::Open)), (ride, Order::Wardrobe(WardrobeRequest::Ride(!rides)))]
}

/// Who may look closely at whom. Without `lets_everyone`, the player may also say it for this one.
pub(super) fn inspect_choices(state: &State, id: u32, lets_everyone: bool) -> Vec<(&'static str, Order)> {
    let is_own = state.greeting().is_some_and(|greeting| greeting.player == id);
    let other = state.creatures().get(id).filter(|other| !is_own && matches!(other.kind, Kind::Player(_)));
    let Some(creature) = other else { return Vec::new() };
    let closeness = creature.closeness;
    let look = match closeness.may_look {
        true => ("inspect-player", InspectRequest::Look(id)),
        false => ("ask-to-inspect", InspectRequest::Ask(id)),
    };
    let allow = match closeness {
        Closeness { is_allowed: true, .. } => ("revoke-inspection", InspectRequest::Revoke(id)),
        Closeness { is_asked: true, .. } => ("allow-inspection", InspectRequest::Allow(id)),
        _ => ("invite-to-inspect", InspectRequest::Invite(id)),
    };
    let allow = (!lets_everyone).then_some(allow);
    [look].into_iter().chain(allow).map(|(name, request)| (name, Order::Inspect(request))).collect()
}

/// What is done with a thing. The official client has one list for the map and another for what is carried, each always
/// in the same order.
fn add_things(entries: &mut List<'_>, place: Place, reach: &Reach<'_>, preset: &str, listed: &BTreeSet<u16>) {
    let Some(found) = reach.to_use(place) else { return };
    let Some(object) = reach.object(found) else { return };
    let has = |flag| object.flags.has(flag);
    let (is_on_map, is_container) = (matches!(place, Place::Tile(_)), object.parts.has(ItemParts::CONTAINER));
    // The classic way has no keys for these.
    let key = if preset == "classic" { "" } else { "(Ctrl)" };
    if is_container {
        entries.add("open", key, Act::Use(found));
        if matches!(place, Place::Inside(..)) {
            entries.add("open-apart", "", Act::OpenApart(found));
        }
    } else if has(Flags::USED_WITH) {
        entries.add("use-with", key, Act::Use(found));
    } else {
        // Also what does nothing by itself, as in the official client: only the server knows.
        entries.add("use", key, Act::Use(found));
    }
    if let Place::Found(in_inbox, place) = place {
        entries.add("open-parent", "", Act::OpenParent { in_inbox, place });
    }
    if !is_on_map {
        add_loot(entries, place, reach, preset, found);
    }
    for (name, flag) in [("wrap", Flags::PACKS), ("unwrap", Flags::UNPACKS)] {
        if has(flag) {
            entries.add(name, "", Act::Pack(found));
        }
    }
    if !is_on_map {
        entries.separate();
        if let Place::Inside(container, _) = place
            && reach.state.containers().get(container).is_some_and(|container| container.has_parent)
        {
            entries.add("move-up", "", Act::MoveUp(found));
        }
    }
    if has(Flags::ROTATES) {
        entries.add("rotate", "", Act::Rotate(found));
    }
    if object.parts.has(ItemParts::PODIUM) {
        // ASSUMED(15.40): right after this one, as their names are in the official client.
        entries.add("customise-podium", "", Act::Ask(Order::Wardrobe(WardrobeRequest::OpenPodium(found.target))));
    }
    if is_on_map {
        add_loot(entries, place, reach, preset, found);
        entries.separate();
    }
    if has(Flags::TAKEN) && !has(Flags::FIXED) {
        entries.add("trade", "", Act::Trade(found));
        if reach.state.has_market_at_hand() && reach.files.trade(found.target.id).market.is_some() {
            let (id, has_tier) = (found.target.id, has_tier(found.target.id, reach.files));
            let tier = if has_tier { reach.tier_of(found) } else { 0 };
            entries.add("show-in-market", "", Act::Ask(Order::SeeOffers(OfferPage::Of { id, tier }, has_tier)));
        }
    }
    entries.separate();
    if is_container && !has(Flags::CORPSE) && !is_on_map {
        entries.add("manage-loot", "", Act::ManageLoot);
    }
    if has(Flags::TAKEN) && !has(Flags::FIXED) && !has(Flags::CORPSE) {
        let name = if listed.contains(&found.target.id) { "unlist-loot" } else { "list-loot" };
        entries.add(name, "", Act::List(found.target.id));
    }
    entries.separate();
    match reach.stows(place, found) {
        Some(Stow::Contents) => entries.add("stow-contents", "", Act::StowContents(found)),
        Some(_) => {
            entries.add("stow", "", Act::Stow(found));
            entries.add("stow-alike", "", Act::Ask(Order::Stow { what: found.target, how: Stow::Alike }));
        }
        None => {}
    }
}

fn add_loot(entries: &mut List<'_>, place: Place, reach: &Reach<'_>, preset: &str, found: Found) {
    if reach.is_corpse(found) && matches!(place, Place::Tile(_)) {
        entries.add("loot-corpse", if preset == "smart" { "(Alt)" } else { "" }, Act::LootCorpse(found));
    } else if reach.is_in_corpse(place) {
        entries.add("loot", "", Act::Loot(found));
    } else if reach.is_reward_chest(found) {
        entries.add("collect-all", "", Act::CollectReward(found));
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
