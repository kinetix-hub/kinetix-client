// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player can do about a party with someone, by the marks that both have, as in the official client.

use kinetix_protocol::{Kind, Order};
use kinetix_script::GameCommand;
use kinetix_state::{Creature, State};

/// The marks of the party. The ones between them are of its members, and tell whether experience is shared.
mod shield {
    /// Invites the player. On the player, who only has guests.
    pub const HOST: u8 = 1;
    pub const GUEST: u8 = 2;
    /// Of another party.
    pub const STRANGER: u8 = 11;
}
/// The bit of the conditions of who is in a fight.
const FIGHTING: u64 = 1 << 7;

/// The even marks are of the leaders.
pub fn leads(creature: &Creature) -> bool {
    creature.is_in_party() && creature.shield.is_multiple_of(2)
}

/// The entries of the menu for this one and what each of them asks for.
pub fn choices(state: &State, id: u32) -> Vec<(&'static str, Order)> {
    let own_id = state.greeting().map(|greeting| greeting.player);
    let creature = |id: u32| state.creatures().get(id);
    let (Some(own), Some(other)) = (own_id.and_then(creature), creature(id)) else { return Vec::new() };
    if !matches!(other.kind, Kind::Player(_)) {
        return Vec::new();
    }
    let leads = own.shield == shield::HOST || leads(own);
    let mut choices = Vec::new();
    if own_id == Some(id) {
        let is_fighting = state.conditions().marks & FIGHTING != 0;
        if is_fighting || !(leads || own.is_in_party()) {
            return choices;
        }
        // Shared is what was asked for, even while someone keeps it from working.
        let shares = own.shield > 4;
        if leads {
            choices.push((if shares { "unshare" } else { "share" }, Order::ShareExperience(!shares)));
        }
        choices.push(("leave-party", Order::LeaveParty));
        return choices;
    }
    match (own.is_in_party(), own.shield, other.shield) {
        (true, ..) if !leads => {}
        (true, _, _) if other.is_in_party() => choices.push(("pass-leadership", Order::PassLeadership(id))),
        (false, shield::HOST, shield::GUEST) | (true, _, shield::GUEST) => {
            choices.push(("revoke-invitation", Order::RevokeInvitation(id)));
        }
        (false, shield::HOST, _) | (.., shield::STRANGER) => {}
        (false, _, shield::HOST) => choices.push(("join-party", Order::JoinParty(id))),
        _ => choices.push(("invite", Order::InviteToParty(id))),
    }
    if other.is_in_party() {
        choices.push(("join-fight", Order::JoinFight(id)));
    }
    choices
}

/// What a script asked for, as the server has to be told. It says whether it is allowed.
pub fn order_of(command: GameCommand, state: &State) -> Option<Order> {
    let known = |id: u32| {
        let creature = state.creatures().get(id)?;
        matches!(creature.kind, Kind::Player(_)).then_some(id)
    };
    Some(match command {
        GameCommand::InviteToParty(id) => Order::InviteToParty(known(id)?),
        GameCommand::JoinParty(id) => Order::JoinParty(known(id)?),
        GameCommand::RevokeInvitation(id) => Order::RevokeInvitation(known(id)?),
        GameCommand::PassLeadership(id) => Order::PassLeadership(known(id)?),
        GameCommand::JoinFight(id) => Order::JoinFight(known(id)?),
        GameCommand::LeaveParty => Order::LeaveParty,
        GameCommand::ShareExperience(shares) => Order::ShareExperience(shares),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use kinetix_core::Direction;
    use kinetix_protocol::{Creature, Greeting, Message, News, Outfit};

    use super::*;

    const OWN: u32 = 1;
    const OTHER: u32 = 2;
    const RAT: u32 = 3;

    fn state(own: u8, other: u8) -> State {
        let mut state = State::default();
        let greeting = Greeting {
            player: OWN,
            beat: 50,
            speed: [857.36, 261.29, -4795.01],
            changes_pvp_frame: false,
            has_expert_mode: false,
            store_images: String::new(),
            coins_in_a_pack: 25,
            chooses_who_finds: false,
        };
        tell(&mut state, Message::Greeting(greeting));
        let who = [(OWN, Kind::Player(4), own), (OTHER, Kind::Player(1), other), (RAT, Kind::Monster, 0)];
        let things = who.map(|(id, kind, shield)| {
            kinetix_protocol::Thing::Creature(Box::new(Creature {
                id,
                new: Some((format!("Number {id}"), 0, 0)),
                kind,
                health: 100,
                direction: Direction::South,
                outfit: Outfit::default(),
                light: (0, 0),
                speed: 200,
                icons: Vec::new(),
                echo: None,
                skull: 0,
                shield,
                bubble: 0,
                frame: 0xFF,
                closeness: kinetix_protocol::Closeness::default(),
                blocks: true,
            }))
        });
        let at = kinetix_core::Position { x: 100, y: 100, z: 7 };
        let tile = kinetix_protocol::Tile { at, things: things.into() };
        tell(&mut state, Message::Map { center: at, tiles: vec![tile] });
        state
    }

    fn tell(state: &mut State, message: Message) {
        state.apply(&message, &|_| false).unwrap();
    }

    fn names(state: &State, id: u32) -> Vec<&'static str> {
        choices(state, id).into_iter().map(|(name, _)| name).collect()
    }

    // From the function of the official client that makes this part of the menu.
    #[test]
    fn the_marks_decide_what_is_offered() {
        for (own, other, expected) in [
            (0, 0, &["invite"][..]),
            (0, 1, &["join-party"]),
            (2, 1, &["join-party"]),
            (0, 11, &[]),
            (1, 2, &["revoke-invitation"]),
            (1, 0, &[]),
            (3, 0, &[]),
            (3, 4, &["join-fight"]),
            (4, 0, &["invite"]),
            (6, 2, &["revoke-invitation"]),
            (8, 7, &["pass-leadership", "join-fight"]),
            (10, 11, &[]),
        ] {
            assert_eq!(names(&state(own, other), OTHER), expected, "{own} and {other}");
        }
        assert!(choices(&state(4, 0), RAT).is_empty() && choices(&state(4, 0), 99).is_empty());
        assert!(choices(&State::default(), OWN).is_empty());
    }

    #[test]
    fn nobody_leaves_a_party_in_a_fight() {
        assert!(names(&state(0, 0), OWN).is_empty() && names(&state(2, 0), OWN).is_empty());
        assert_eq!(names(&state(3, 4), OWN), ["leave-party"]);
        assert_eq!(names(&state(1, 2), OWN), ["share", "leave-party"]);
        assert_eq!(names(&state(4, 3), OWN), ["share", "leave-party"]);
        let mut state = state(8, 7);
        assert_eq!(choices(&state, OWN)[0], ("unshare", Order::ShareExperience(false)));
        tell(&mut state, Message::Conditions { marks: FIGHTING, taint: 0 });
        assert!(names(&state, OWN).is_empty());
    }

    #[test]
    fn a_script_only_asks_about_players_that_are_known() {
        let mut state = state(0, 0);
        assert_eq!(order_of(GameCommand::InviteToParty(OTHER), &state), Some(Order::InviteToParty(OTHER)));
        assert_eq!(order_of(GameCommand::InviteToParty(RAT), &state), None);
        assert_eq!(order_of(GameCommand::JoinParty(99), &state), None);
        assert_eq!(order_of(GameCommand::LeaveParty, &state), Some(Order::LeaveParty));
        tell(&mut state, Message::Creature { id: OTHER, news: News::Vocation(2) });
        assert_eq!(state.creatures().get(OTHER).unwrap().kind, Kind::Player(2));
    }
}
