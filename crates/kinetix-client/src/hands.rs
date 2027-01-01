// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player does with things by the mouse: looks at them, uses them, uses one with another and carries them. It
//! only asks: the server says what happens.

mod amount;
mod company;
mod entries;
mod keeping;
mod loot;
mod pick;
mod preset;

use std::collections::BTreeSet;

use kinetix_assets::{Appearance, Appearances, FirstAction, Flags};
use kinetix_core::{ItemParts, Position};
use kinetix_protocol::{Aim, Order, Spot, Target};
use kinetix_render::{Point, Rect};
use kinetix_state::State;
use winit::keyboard::KeyCode;

use crate::battle;
use crate::containers;
use crate::fight::Fight;
use crate::imbuing::tracker;
use crate::inventory;
use crate::locker;
use crate::map::Sight;
use crate::stage::{Asker, Stage};
use amount::{Amount, Purpose};
use entries::Act;
pub use entries::copy;
pub use pick::{Found, Pile};
pub use preset::Held;
use preset::{Deed, Press, deed};

/// How far the pointer goes with the button down before it carries something, in pixels of the screen.
const CARRIED: f32 = 4.0;
const PRESET: &str = "options.mouse";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// How the pointer looks while the hands are busy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    Aims,
    /// Nothing there receives it.
    Refused,
}

/// What the pointer can be over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Tile(Position),
    /// Of the body. Zero is wherever it fits.
    Worn(u8),
    /// Of a container. Without a slot, it is wherever the server puts it.
    Inside(u8, Option<u8>),
    /// Someone in a list of creatures.
    Listed(u32),
    /// Among what the search in the locker found, in the inbox or in the depot.
    Found(bool, u8),
}

/// In the place of a slot: wherever there is room, and the container that this one is in.
const ANYWHERE: u8 = 255;
const PARENT: u8 = 254;

impl Place {
    /// `None` where nothing can be left.
    fn spot(self) -> Option<Spot> {
        Some(match self {
            Self::Tile(at) => Spot::Tile { at, index: 0 },
            Self::Worn(slot) => Spot::Worn(slot),
            Self::Inside(container, slot) => Spot::Inside { container, slot: slot.unwrap_or(ANYWHERE) },
            // ASSUMED(15.40): nothing can be left there.
            Self::Listed(_) | Self::Found(..) => return None,
        })
    }

    fn holds(self, target: Target) -> bool {
        match (self, target.spot) {
            (Self::Tile(at), Spot::Tile { at: other, .. }) => at == other,
            (Self::Worn(slot), Spot::Worn(other)) => slot == other,
            (Self::Inside(..), Spot::Inside { .. }) => self.spot() == Some(target.spot),
            _ => false,
        }
    }
}

/// What is seen of the game now.
pub struct Reach<'a> {
    pub view: &'a dyn Sight,
    pub state: &'a State,
    pub files: &'a Appearances,
    pub fight: &'a Fight,
    /// Where the map is on the screen.
    pub room: Rect,
}

impl Reach<'_> {
    fn pile(&self, at: Position) -> Pile<'_> {
        Pile::new(self.state, self.files, at)
    }

    fn place(&self, stage: &Stage, at: Point) -> Option<Place> {
        if let Some(path) = stage.interface.thing_under() {
            let inside = || containers::place_of(path).map(|(container, slot)| Place::Inside(container, slot));
            let listed = || battle::creature_of(path, stage).map(Place::Listed);
            let found = || locker::place_of(path, stage).map(|(in_inbox, place)| Place::Found(in_inbox, place));
            let worn = inventory::slot_of(path).or_else(|| tracker::place_of(path, stage));
            return worn.map(Place::Worn).or_else(inside).or_else(listed).or_else(found);
        }
        if !stage.interface.is_over_game() {
            return None;
        }
        self.view.tile_at(at, self.room, &|at| self.pile(at).is_seen()).map(Place::Tile)
    }

    fn worn(&self, slot: u8) -> Option<Found> {
        let item = self.state.worn(slot)?;
        Some(Found { target: Target { spot: Spot::Worn(slot), id: item.id }, creature: None, amount: item.amount })
    }

    fn inside(&self, container: u8, slot: Option<u8>) -> Option<Found> {
        let slot = slot?;
        let item = self.state.containers().get(container)?.items.get(usize::from(slot))?;
        let target = Target { spot: Spot::Inside { container, slot }, id: item.id };
        Some(Found { target, creature: None, amount: item.amount })
    }

    /// Whether something can be left there.
    fn receives(&self, place: Place) -> bool {
        let Place::Inside(container, _) = place else { return place.spot().is_some() };
        self.state.containers().get(container).is_some_and(|container| container.can_change)
    }

    /// In which window a container opens: the one of the container it is in, or another.
    fn window_for(&self, found: Found) -> u8 {
        match found.target.spot {
            Spot::Inside { container, .. } => container,
            _ => self.state.containers().free_window(),
        }
    }

    fn object(&self, found: Found) -> Option<&Appearance> {
        self.files.object(found.target.id).filter(|_| found.creature.is_none())
    }

    fn to_look(&self, place: Place) -> Option<Found> {
        match place {
            Place::Tile(at) => self.pile(at).to_look(),
            Place::Worn(slot) => self.worn(slot),
            Place::Inside(container, slot) => self.inside(container, slot),
            Place::Found(in_inbox, slot) => self.found(in_inbox, slot),
            Place::Listed(_) => None,
        }
    }

    fn to_use(&self, place: Place) -> Option<Found> {
        match place {
            Place::Tile(at) => self.pile(at).to_use(),
            Place::Worn(slot) => self.worn(slot),
            Place::Inside(container, slot) => self.inside(container, slot),
            Place::Found(in_inbox, slot) => self.found(in_inbox, slot),
            Place::Listed(_) => None,
        }
    }

    fn position(&self, place: Place) -> Option<Position> {
        match place {
            Place::Tile(at) => Some(at),
            Place::Listed(creature) => self.state.creatures().get(creature)?.at,
            Place::Worn(_) | Place::Inside(..) | Place::Found(..) => None,
        }
    }

    fn tier_of(&self, found: Found) -> u8 {
        self.item_of(found).map_or(0, |item| item.tier)
    }

    /// How many can be carried away.
    fn pile_of(&self, found: Found) -> u8 {
        let is_pile = self.object(found).is_some_and(|object| object.flags.has(Flags::COUNTED));
        if is_pile { found.amount.max(1) } else { 1 }
    }

    /// What one click does when the mouse chooses.
    // ASSUMED(15.40): what is usable is used, and anything else that is not only the ground is looked at. The files say
    // it for few things, and the help of the options for the rest.
    fn first_deed(&self, place: Place) -> Deed {
        if self.someone(place).is_some() {
            return Deed::Meet;
        }
        let Some(object) = self.to_use(place).and_then(|found| self.object(found)) else { return Deed::Look };
        let is_used = [Flags::USABLE, Flags::FORCED_USE, Flags::USED_WITH].iter().any(|&flag| object.flags.has(flag));
        let is_ground = !object.flags.has(Flags::BLOCKS_WAY)
            && [Flags::GROUND, Flags::CLIP, Flags::BOTTOM, Flags::TOP].iter().any(|&flag| object.flags.has(flag));
        match object.first_action {
            FirstAction::Use | FirstAction::Open => Deed::Use,
            FirstAction::Look => Deed::Look,
            FirstAction::Walk => Deed::Walk,
            FirstAction::None if is_used || object.parts.has(ItemParts::CONTAINER) => Deed::Use,
            FirstAction::None if is_ground => Deed::Walk,
            FirstAction::None => Deed::Look,
        }
    }
}

/// Waits for the player to point at something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aimed {
    /// Is used with it.
    Thing(Found),
    /// Is shown to the player who is there.
    Trade(Found),
    /// Is cast there, by its words.
    Spell(String),
    /// This one only wants to know what it is.
    Choice(Asker),
}

/// What the player pointed at, when that was all that was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picked {
    pub asker: Asker,
    pub target: Target,
    pub tier: u8,
}

struct Pressed {
    at: Point,
    place: Option<Place>,
    press: Press,
}

#[derive(Default)]
pub struct Hands {
    pointer: Point,
    pub held: Held,
    left: bool,
    right: bool,
    pressed: Option<Pressed>,
    carried: Option<Found>,
    aimed: Option<Aimed>,
    amount: Option<Amount>,
    /// The container that goes empty to the stash, if the player agrees.
    emptied: Option<Target>,
    /// What each entry of the menu does.
    acts: Vec<Act>,
    /// What the server has to be asked for.
    orders: Vec<Order>,
    /// Why something was not done, in the words of the game.
    pub refusal: Option<&'static str>,
    /// Where the player wants to go.
    pub walk_to: Option<Position>,
    /// Who the player wants to talk with in a tab.
    pub spoken_to: Option<String>,
    /// What was let go where the hands leave nothing, with its number and tier.
    pub dropped: Option<(u16, u8)>,
    pub picked: Option<Picked>,
    /// The things of the loot list, for the menu.
    pub listed: BTreeSet<u16>,
    /// What the player wants to put in that list, or take from it.
    pub to_list: Option<u16>,
}

impl Hands {
    pub fn moved(&mut self, at: Point, reach: &Reach<'_>, stage: &mut Stage) {
        self.pointer = at;
        let is_far = |pressed: &Pressed| {
            let is_left = pressed.press == Press::Left;
            is_left && (pressed.at.x - at.x).hypot(pressed.at.y - at.y) >= CARRIED
        };
        if self.aimed.is_none()
            && let Some(pressed) = self.pressed.take_if(|pressed| is_far(pressed))
        {
            self.carried = match pressed.place {
                Some(Place::Tile(at)) => reach.pile(at).to_move(),
                Some(Place::Worn(slot)) => reach.worn(slot),
                Some(Place::Inside(container, slot)) => reach.inside(container, slot),
                Some(Place::Found(in_inbox, slot)) => reach.found(in_inbox, slot),
                Some(Place::Listed(_)) | None => None,
            };
            if self.carried.is_none() {
                self.pressed = Some(Pressed { at, ..pressed });
            }
        }
        stage.interface.mark_receiver(self.carried.is_some());
    }

    /// Before the interface knows of it, so that a press that closes a menu does nothing else.
    pub fn press(&mut self, button: Button, reach: &Reach<'_>, stage: &Stage) {
        match button {
            Button::Left => self.left = true,
            Button::Right => self.right = true,
        }
        if self.carried.is_some() || stage.interface.has_popup() {
            return;
        }
        let press = match button {
            _ if self.left && self.right => Press::Both,
            Button::Left => Press::Left,
            Button::Right => Press::Right,
        };
        let place = reach.place(stage, self.pointer);
        self.pressed = Some(Pressed { at: self.pointer, place, press });
    }

    pub fn release(&mut self, button: Button, reach: &Reach<'_>, stage: &mut Stage) {
        match button {
            Button::Left => self.left = false,
            Button::Right => self.right = false,
        }
        let place = reach.place(stage, self.pointer);
        if button == Button::Left
            && let Some(carried) = self.carried.take()
        {
            stage.interface.mark_receiver(false);
            match place {
                Some(place) if !place.holds(carried.target) && reach.receives(place) => {
                    self.drop(carried, place, reach, stage);
                }
                None if carried.creature.is_none() => {
                    self.dropped = Some((carried.target.id, reach.tier_of(carried)));
                }
                _ => {}
            }
            return;
        }
        let Some(pressed) = self.pressed.take() else { return };
        if let Some(aimed) = self.aimed.take() {
            if pressed.press == Press::Left
                && let Some(place) = place
            {
                self.point_at(aimed, place, reach);
            }
            return;
        }
        let Some(place) = place.filter(|&place| pressed.place == Some(place)) else { return };
        let preset = stage.text(PRESET);
        if self.take_loot(&preset, pressed.press, place, reach, stage) {
            return;
        }
        let Some(deed) = deed(&preset, pressed.press, self.held) else { return };
        self.act(if deed == Deed::Smart { reach.first_deed(place) } else { deed }, place, reach, stage);
    }

    fn act(&mut self, deed: Deed, place: Place, reach: &Reach<'_>, stage: &mut Stage) {
        match deed {
            Deed::Look if matches!(place, Place::Listed(_)) => {
                self.orders.extend(reach.someone(place).map(Order::LookAt))
            }
            Deed::Look => self.orders.extend(reach.to_look(place).map(|found| Order::Look(found.target))),
            Deed::Meet => self.meet(place, reach),
            Deed::Walk if matches!(place, Place::Listed(_)) => self.meet(place, reach),
            // Who is there comes before the things.
            Deed::Use if reach.someone(place).is_some() => self.meet(place, reach),
            Deed::Use => {
                if let Some(found) = reach.to_use(place) {
                    self.use_it(found, reach);
                }
            }
            Deed::Menu => {
                let preset = stage.text(PRESET);
                let (acts, entries) = entries::of(
                    place,
                    reach,
                    &preset,
                    &self.listed,
                    stage.choices.keys.lets_everyone_inspect,
                    &stage.interface,
                );
                self.acts = acts;
                stage.open_things_menu(Asker::Hands, entries);
            }
            Deed::Walk => {
                if let Place::Tile(at) = place {
                    self.walk_to = Some(at);
                }
            }
            Deed::Smart => {}
        }
    }

    /// What is used with another thing waits for it.
    fn use_it(&mut self, found: Found, reach: &Reach<'_>) {
        let Some(object) = reach.object(found) else { return };
        if object.flags.has(Flags::USED_WITH) && !object.parts.has(ItemParts::CONTAINER) {
            self.aimed = Some(Aimed::Thing(found));
        } else {
            self.orders.push(Order::Use { what: found.target, window: reach.window_for(found) });
        }
    }

    fn point_at(&mut self, aimed: Aimed, place: Place, reach: &Reach<'_>) {
        match aimed {
            Aimed::Thing(found) => self.use_with(found, place, reach),
            Aimed::Trade(found) => self.offer(found, place, reach),
            Aimed::Spell(words) => {
                self.orders.extend(reach.position(place).map(|at| Order::Cast { words, aim: Aim::Chosen(at) }));
            }
            Aimed::Choice(asker) => {
                let found = reach.to_use(place).filter(|found| found.creature.is_none());
                self.picked = found.map(|found| Picked { asker, target: found.target, tier: reach.tier_of(found) });
            }
        }
    }

    fn use_with(&mut self, what: Found, place: Place, reach: &Reach<'_>) {
        let other = match place {
            Place::Tile(at) => reach.pile(at).to_receive(),
            Place::Worn(slot) => reach.worn(slot),
            Place::Inside(container, slot) => reach.inside(container, slot),
            Place::Found(in_inbox, slot) => reach.found(in_inbox, slot),
            Place::Listed(creature) => {
                self.orders.push(Order::UseOn { what: what.target, creature });
                return;
            }
        };
        self.orders.extend(other.map(|other| match other.creature {
            Some(creature) => Order::UseOn { what: what.target, creature },
            None => Order::UseWith(what.target, other.target),
        }));
    }

    /// Everything goes, unless the keys say something else. The player chose whether Ctrl asks how many, or its lack.
    fn drop(&mut self, what: Found, place: Place, reach: &Reach<'_>, stage: &mut Stage) {
        let all = reach.pile_of(what);
        let Some(to) = place.spot() else { return };
        if self.held.ctrl != stage.choices.keys.ctrl_drags_all && !self.held.shift && all > 1 {
            self.amount = Some(Amount::ask(Purpose::Move { what: what.target, to }, all.into(), stage));
            return;
        }
        let amount = if self.held.shift { 1 } else { all };
        self.orders.push(Order::Move { what: what.target, to, amount });
    }

    /// Does what was chosen in the windows of the hands. Returns what to ask the server for.
    pub fn update(&mut self, reach: &Reach<'_>, stage: &mut Stage) -> Vec<Order> {
        if let Some(act) = stage.take_choice(Asker::Hands).and_then(|chosen| self.acts.get(chosen).cloned()) {
            match act {
                Act::LookAt(creature) => self.orders.push(Order::LookAt(creature)),
                Act::Meet(creature) => self.meet_who(creature, reach),
                Act::Follow(creature) => self.follow(creature, reach),
                Act::Message(name) => self.spoken_to = Some(name),
                Act::Look(found) => self.orders.push(Order::Look(found.target)),
                Act::Use(found) => self.use_it(found, reach),
                Act::OpenApart(found) => {
                    let window = reach.state.containers().free_window();
                    self.orders.push(Order::Use { what: found.target, window });
                }
                Act::MoveUp(found) => {
                    if let Spot::Inside { container, .. } = found.target.spot {
                        let (to, amount) = (Spot::Inside { container, slot: PARENT }, reach.pile_of(found));
                        self.orders.push(Order::Move { what: found.target, to, amount });
                    }
                }
                Act::Trade(found) => self.aimed = Some(Aimed::Trade(found)),
                Act::OpenParent { in_inbox, place } => self.orders.push(Order::OpenFound { in_inbox, place }),
                Act::Stow(found) => self.stow(found, reach, stage),
                Act::StowContents(found) => self.stow_contents(found, stage),
                Act::Rotate(found) => self.orders.push(Order::Rotate(found.target)),
                Act::Pack(found) => self.orders.push(Order::Pack(found.target)),
                Act::Loot(found) => self.orders.push(Order::Loot { what: found.target, with_others: false }),
                Act::LootCorpse(found) => self.orders.push(loot::loot(found, stage)),
                Act::CollectReward(found) => self.orders.push(Order::CollectReward(found.target)),
                Act::List(id) => self.to_list = Some(id),
                Act::ManageLoot => stage.open_window(crate::loot::WINDOW),
                Act::Explain(id) => stage.change("cyclopedia-choice.item", u32::from(id).into()),
                Act::Copy(name) => entries::copy(name),
                Act::Ask(order) => self.orders.push(order),
            }
        }
        if let Some(amount) = &mut self.amount {
            amount.update(stage);
        }
        std::mem::take(&mut self.orders)
    }

    /// Answers the window that asks how many. `None` gives up.
    pub fn choose_amount(&mut self, is_agreed: bool, stage: &mut Stage) {
        let Some(mut amount) = self.amount.take() else { return };
        amount.update(stage);
        Amount::close(stage);
        self.orders.extend(is_agreed.then(|| amount.order()));
    }

    /// Returns whether the key was for the hands.
    pub fn key(&mut self, code: KeyCode, stage: &mut Stage) -> bool {
        if let Some(amount) = &mut self.amount {
            match code {
                KeyCode::Enter | KeyCode::NumpadEnter => self.choose_amount(true, stage),
                KeyCode::Escape => self.choose_amount(false, stage),
                _ => amount.key(code, self.held, stage),
            }
            return true;
        }
        if code == KeyCode::Escape && self.is_busy() {
            self.let_go(stage);
            return true;
        }
        false
    }

    /// Something is carried, or waits for the player to point.
    pub fn is_busy(&self) -> bool {
        self.aimed.is_some() || self.carried.is_some()
    }

    pub fn is_carrying(&self) -> bool {
        self.carried.is_some()
    }

    pub fn aim(&mut self, aimed: Aimed) {
        self.aimed = Some(aimed);
    }

    /// Lets the player point at something, for who asked.
    pub fn choose(&mut self, asker: Asker) {
        self.picked = None;
        self.aimed = Some(Aimed::Choice(asker));
    }

    pub fn is_choosing(&self, asker: Asker) -> bool {
        self.aimed == Some(Aimed::Choice(asker))
    }

    pub fn stop_choosing(&mut self, asker: Asker) {
        self.aimed.take_if(|aimed| *aimed == Aimed::Choice(asker));
    }

    pub fn take_picked(&mut self, asker: Asker) -> Option<Picked> {
        self.picked.take_if(|picked| picked.asker == asker)
    }

    /// Asks the server for something that was not done by the mouse.
    pub fn order(&mut self, order: Order) {
        self.orders.push(order);
    }

    /// Uses it with what is under the pointer. Returns false when nothing is.
    pub fn use_at_pointer(&mut self, what: Found, reach: &Reach<'_>, stage: &Stage) -> bool {
        let place = reach.place(stage, self.pointer);
        if let Some(place) = place {
            self.use_with(what, place, reach);
        }
        place.is_some()
    }

    /// The tile under the pointer, or the one of who is.
    pub fn position_at_pointer(&self, reach: &Reach<'_>, stage: &Stage) -> Option<Position> {
        reach.position(reach.place(stage, self.pointer)?)
    }

    /// Gives up what was going on.
    pub fn let_go(&mut self, stage: &mut Stage) {
        stage.interface.mark_receiver(false);
        if self.amount.is_some() {
            Amount::close(stage);
        }
        let listed = std::mem::take(&mut self.listed);
        *self = Self { pointer: self.pointer, held: self.held, listed, ..Self::default() };
    }

    pub fn grip(&self, reach: &Reach<'_>, stage: &Stage) -> Option<Grip> {
        self.is_busy().then(|| if reach.place(stage, self.pointer).is_some() { Grip::Aims } else { Grip::Refused })
    }
}

#[cfg(test)]
mod tests;
