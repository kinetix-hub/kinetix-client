// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Who the player attacks, follows and points at, and how it fights. The server only says when it is over, so what was
//! asked for is kept here.

use kinetix_core::{Position, light_color};
use kinetix_protocol::{Message, News, Order, Tactics};
use kinetix_script::GameCommand;
use kinetix_state::State;
use kinetix_ui::Interface;

pub type Tone = [u8; 3];

/// Why something on the map has another color over its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lit {
    Pointed,
    Attacked,
    Followed,
}

/// What the pointer is over, on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub at: Position,
    /// The thing that would be used, by its place on the tile.
    pub item: Option<u8>,
}

/// What the player wants to see of a fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wanted {
    /// The frames of who fights, and the ones of the fights between players.
    pub frames: bool,
    pub pvp_frames: bool,
    /// How who is attacked or followed is marked.
    pub target_frame: bool,
    pub target_color: bool,
    /// The tile, the thing or the creature that the pointer is over.
    pub pointed: bool,
}

impl Default for Wanted {
    fn default() -> Self {
        Self { frames: true, pvp_frames: true, target_frame: true, target_color: true, pointed: true }
    }
}

/// Milliseconds that the frame of someone who just hit is seen.
const FLASH: u64 = 1000;
/// Creatures that hit at the same time. More than what fits around the player.
const MOST_FLASHES: usize = 64;
const NO_FRAME: u8 = 0xFF;
/// The colors of the server end here.
const COLORS: u8 = 216;

/// The colors of the frames, and the ones while the pointer is over the creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Tones {
    pointed: Tone,
    attacked: [Tone; 2],
    followed: [Tone; 2],
}

#[derive(Default)]
pub struct Fight {
    attacked: Option<u32>,
    followed: Option<u32>,
    pointed: Option<u32>,
    /// Each time the player chose someone.
    count: u32,
    tactics: Tactics,
    /// Who hit, in which color, and until when it is seen.
    flashes: Vec<(u32, u8, u64)>,
    tones: Tones,
    has_changed: bool,
    mark: Option<Mark>,
    pub wanted: Wanted,
}

impl Fight {
    pub fn attacked(&self) -> Option<u32> {
        self.attacked
    }

    pub fn followed(&self) -> Option<u32> {
        self.followed
    }

    pub fn pointed(&self) -> Option<u32> {
        self.pointed
    }

    pub fn tactics(&self) -> Tactics {
        self.tactics
    }

    /// The colors come from the files of the interface.
    pub fn dress(&mut self, interface: &Interface) {
        let of =
            |variable: &str| interface.color(variable).map_or([255; 3], |color| [color.red, color.green, color.blue]);
        let tones = Tones {
            pointed: of("--frame-pointed"),
            attacked: [of("--frame-attacked"), of("--frame-attacked-pointed")],
            followed: [of("--frame-followed"), of("--frame-followed-pointed")],
        };
        self.has_changed |= self.tones != tones;
        self.tones = tones;
    }

    /// Whether the frames are not the ones of the last time that it was asked.
    pub fn take_change(&mut self) -> bool {
        std::mem::take(&mut self.has_changed)
    }

    pub fn point(&mut self, creature: Option<u32>) {
        self.has_changed |= self.pointed != creature;
        self.pointed = creature;
    }

    pub fn mark(&mut self, mark: Option<Mark>) {
        let mark = mark.filter(|_| self.wanted.pointed);
        self.has_changed |= self.mark != mark;
        self.mark = mark;
    }

    /// What the pointer is over, if the player wants to see it.
    pub fn marked(&self) -> Option<Mark> {
        self.mark
    }

    /// The color over a creature.
    pub fn lit(&self, creature: u32) -> Option<Lit> {
        let of = |who: Option<u32>| who == Some(creature);
        match self.wanted {
            wanted if wanted.target_color && of(self.attacked) => Some(Lit::Attacked),
            wanted if wanted.target_color && of(self.followed) => Some(Lit::Followed),
            wanted if wanted.pointed && of(self.pointed) => Some(Lit::Pointed),
            _ => None,
        }
    }

    /// The order as it goes to the server. Each choice has its number.
    pub fn numbered(&self, order: Order) -> Order {
        let count = self.count.wrapping_add(1);
        match order {
            Order::Attack { creature, .. } => Order::Attack { creature, count },
            Order::Follow { creature, .. } => Order::Follow { creature, count },
            other => other,
        }
    }

    /// What a script asked for, as the server has to be told. `None` for what already is so.
    pub fn order_of(&self, command: GameCommand, state: &State) -> Option<Order> {
        let someone = |creature: u32, now: Option<u32>| {
            let is_new = now.unwrap_or(0) != creature;
            (is_new && (creature == 0 || state.creatures().get(creature).is_some())).then_some(creature)
        };
        let tactics = match command {
            GameCommand::Attack(creature) => {
                return Some(Order::Attack { creature: someone(creature, self.attacked)?, count: 0 });
            }
            GameCommand::Follow(creature) => {
                return Some(Order::Follow { creature: someone(creature, self.followed)?, count: 0 });
            }
            GameCommand::Chase(chases) => Tactics { chases, ..self.tactics },
            GameCommand::Secure(is_secure) => Tactics { is_secure, ..self.tactics },
            GameCommand::FightAs(pvp) => Tactics { pvp, ..self.tactics },
            _ => return None,
        };
        (tactics != self.tactics).then_some(Order::Tactics(tactics))
    }

    /// The server was asked for this.
    pub fn asked(&mut self, order: &Order) {
        let someone = |creature: u32| (creature != 0).then_some(creature);
        // Who attacks no longer follows, and the other way around.
        let (attacked, followed) = match *order {
            Order::Attack { creature, .. } => (someone(creature), self.followed.filter(|_| creature == 0)),
            Order::Follow { creature, .. } => (self.attacked.filter(|_| creature == 0), someone(creature)),
            Order::Stop => (None, None),
            Order::Tactics(tactics) => {
                self.tactics = tactics;
                return;
            }
            _ => return,
        };
        if let Order::Attack { count, .. } | Order::Follow { count, .. } = *order {
            self.count = count;
        }
        self.has_changed |= (self.attacked, self.followed) != (attacked, followed);
        (self.attacked, self.followed) = (attacked, followed);
    }

    pub fn hear(&mut self, message: &Message, now: u64) {
        match message {
            Message::TargetLost => {
                self.has_changed |= self.attacked.is_some() || self.followed.is_some();
                (self.attacked, self.followed) = (None, None);
            }
            Message::Tactics(tactics) => self.tactics = *tactics,
            Message::Creature { id, news: News::Frame { stays: false, color } } => {
                self.flashes.retain(|(who, _, until)| who != id && *until > now);
                if self.flashes.len() < MOST_FLASHES {
                    self.flashes.push((*id, *color, now + FLASH));
                }
            }
            _ => {}
        }
    }

    /// The frames of a creature, from outside: the choice of the player, the fight between players and who just hit.
    /// `stays` is the one that the server gave it.
    pub fn frames(&self, creature: u32, stays: u8, now: u64) -> [Option<Tone>; 3] {
        let of = |who: Option<u32>| who == Some(creature);
        let is_pointed = of(self.pointed);
        // In the list there is a frame with any of the two marks, as in the official client.
        let is_marked = self.wanted.target_frame || self.wanted.target_color;
        let [plain, light] = match (is_marked && of(self.attacked), is_marked && of(self.followed)) {
            (true, _) => self.tones.attacked.map(Some),
            (_, true) => self.tones.followed.map(Some),
            _ => [None, Some(self.tones.pointed)],
        };
        let told = |color: u8| (color < COLORS).then(|| light_color(color));
        let flash = self.flashes.iter().find(|(who, _, until)| *who == creature && *until > now);
        [
            if is_pointed { light } else { plain },
            Some(stays).filter(|&color| color != NO_FRAME).and_then(told),
            flash.and_then(|&(_, color, _)| told(color)),
        ]
    }

    /// The frames of a creature on the map, where who is only pointed at has none.
    pub fn frames_on_map(&self, creature: u32, stays: u8, now: u64) -> [Option<Tone>; 3] {
        let [chosen, told, flash] = self.frames(creature, stays, now);
        let is_chosen = [self.attacked, self.followed].contains(&Some(creature));
        // ASSUMED(15.40): the ones "in fights against creatures" are of who was chosen and of who hits.
        let Wanted { frames, pvp_frames, target_frame, .. } = self.wanted;
        [chosen.filter(|_| is_chosen && frames && target_frame), told.filter(|_| pvp_frames), flash.filter(|_| frames)]
    }

    /// In how many milliseconds a frame goes away by itself.
    pub fn next_change(&self, now: u64) -> Option<u32> {
        let left = self.flashes.iter().filter_map(|(.., until)| until.checked_sub(now)).filter(|&left| left > 0);
        left.min().and_then(|left| u32::try_from(left).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Tone = [255, 0, 0];
    const PINK: Tone = [255, 128, 128];
    const GREEN: Tone = [0, 255, 0];
    const WHITE: Tone = [255; 3];

    fn fight() -> Fight {
        let tones = Tones { pointed: WHITE, attacked: [RED, PINK], followed: [GREEN, WHITE] };
        Fight { tones, ..Fight::default() }
    }

    fn ask(fight: &mut Fight, order: Order) -> Order {
        let order = fight.numbered(order);
        fight.asked(&order);
        order
    }

    #[test]
    fn one_is_attacked_or_followed() {
        let mut fight = fight();
        let first = ask(&mut fight, Order::Attack { creature: 7, count: 0 });
        assert_eq!(first, Order::Attack { creature: 7, count: 1 });
        assert!(fight.take_change() && !fight.take_change());
        assert_eq!(fight.frames(7, 0xFF, 0), [Some(RED), None, None]);
        assert_eq!(ask(&mut fight, Order::Follow { creature: 8, count: 0 }), Order::Follow { creature: 8, count: 2 });
        assert_eq!((fight.attacked(), fight.followed()), (None, Some(8)));
        // Nobody to attack does not mean that nobody is followed.
        ask(&mut fight, Order::Attack { creature: 0, count: 0 });
        assert_eq!(fight.frames(8, 0xFF, 0), [Some(GREEN), None, None]);
        ask(&mut fight, Order::Stop);
        assert_eq!(fight.followed(), None);
        ask(&mut fight, Order::Attack { creature: 7, count: 0 });
        fight.hear(&Message::TargetLost, 0);
        assert_eq!(fight.attacked(), None);
    }

    #[test]
    fn the_pointer_makes_the_frame_lighter() {
        let mut fight = fight();
        fight.point(Some(7));
        assert_eq!(fight.frames(7, 0xFF, 0)[0], Some(WHITE));
        assert_eq!(fight.frames(8, 0xFF, 0)[0], None);
        assert_eq!(fight.frames_on_map(7, 0xFF, 0)[0], None);
        ask(&mut fight, Order::Attack { creature: 7, count: 0 });
        assert_eq!(fight.frames(7, 0xFF, 0)[0], Some(PINK));
        assert_eq!(fight.frames_on_map(7, 0xFF, 0)[0], Some(PINK));
    }

    #[test]
    fn who_hits_is_seen_for_a_moment_inside_of_the_other_frames() {
        let mut fight = fight();
        let hit = |id: u32| Message::Creature { id, news: News::Frame { stays: false, color: 180 } };
        fight.hear(&hit(7), 100);
        assert_eq!(fight.frames(7, 210, 100), [None, Some([255, 255, 0]), Some([255, 0, 0])]);
        assert_eq!(fight.next_change(600), Some(500));
        assert_eq!((fight.frames(7, 0xFF, 1100), fight.next_change(1100)), ([None; 3], None));
        (0..500).for_each(|id| fight.hear(&hit(id), 200));
        assert_eq!(fight.flashes.len(), MOST_FLASHES);
    }

    #[test]
    fn frames_that_are_not_wanted_are_only_missing_on_the_map() {
        let mut fight = fight();
        ask(&mut fight, Order::Attack { creature: 7, count: 0 });
        fight.hear(&Message::Creature { id: 7, news: News::Frame { stays: false, color: 180 } }, 0);
        let all = fight.frames(7, 210, 0);
        assert!(all.iter().all(Option::is_some));
        assert_eq!(fight.frames_on_map(7, 210, 0), all);
        fight.wanted.frames = false;
        assert_eq!(fight.frames_on_map(7, 210, 0), [None, all[1], None]);
        fight.wanted = Wanted { pvp_frames: false, ..Wanted::default() };
        assert_eq!(fight.frames_on_map(7, 210, 0), [all[0], None, all[2]]);
        assert_eq!(fight.frames(7, 210, 0), all);
    }

    #[test]
    fn who_is_attacked_is_marked_as_the_player_wants() {
        let mut fight = fight();
        fight.point(Some(7));
        assert_eq!(fight.lit(7), Some(Lit::Pointed));
        ask(&mut fight, Order::Attack { creature: 7, count: 0 });
        assert_eq!((fight.lit(7), fight.lit(8)), (Some(Lit::Attacked), None));
        fight.wanted.target_frame = false;
        assert_eq!(fight.frames_on_map(7, 0xFF, 0)[0], None);
        assert_eq!(fight.frames(7, 0xFF, 0)[0], Some(PINK));
        fight.wanted.target_color = false;
        // Only the pointer is left.
        assert_eq!((fight.lit(7), fight.frames(7, 0xFF, 0)[0]), (Some(Lit::Pointed), Some(WHITE)));
        ask(&mut fight, Order::Follow { creature: 7, count: 0 });
        fight.wanted.target_color = true;
        assert_eq!(fight.lit(7), Some(Lit::Followed));
    }

    #[test]
    fn a_mark_that_is_not_wanted_is_not_there() {
        let mut fight = fight();
        let mark = Mark { at: Position { x: 1, y: 2, z: 7 }, item: Some(3) };
        fight.mark(Some(mark));
        assert!(fight.take_change() && fight.marked() == Some(mark));
        fight.wanted.pointed = false;
        fight.mark(Some(mark));
        assert!(fight.take_change() && fight.marked().is_none());
    }
}
