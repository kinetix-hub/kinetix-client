// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What can be done with the buttons of the window, and why not when it cannot.

use kinetix_protocol::{
    Candidate, Guild, GuildEvent, GuildInvitation, GuildRank, GuildWar, Member, RankLevel, WarOffer,
};

use super::known::Known;

/// As many as the server keeps.
const MOST_RANKS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Join,
    Decline,
    ViewInvitation,
    Withdraw,
    ViewApplication,
    Found,
    ChooseEmblem,
    Leave,
    Vote,
    GiveRank,
    GiveTitle,
    Hold,
    Exclude,
    PassLeadership,
    Invite,
    Uninvite,
    Accept,
    Reject,
    AddRank,
    RenameRank,
    SetGoal,
    RankUp,
    RankDown,
    RemoveRank,
    DepositGold,
    WithdrawGold,
    DeclareWar,
    ViewEnemy,
    Surrender,
    AcceptWar,
    ChangeTerms,
    RefuseWar,
    CancelWar,
    Announce,
    ChangeEvent,
    CancelEvent,
    ViewEventGuild,
    ViewGuild,
    Apply,
    DeclareOn,
    ApplyToPage,
    SaveMotto,
    SaveDescription,
    ChangeEmblem,
    TakeApplications,
    Disband,
}

use Deed::*;

impl Deed {
    /// With the names that the windows use.
    pub const ALL: [(Self, &str); 46] = [
        (Join, "join"),
        (Decline, "decline"),
        (ViewInvitation, "view-invitation"),
        (Withdraw, "unapply"),
        (ViewApplication, "view-application"),
        (Found, "found"),
        (ChooseEmblem, "choose-emblem"),
        (Leave, "leave"),
        (Vote, "vote"),
        (GiveRank, "give-rank"),
        (GiveTitle, "give-title"),
        (Hold, "hold"),
        (Exclude, "exclude"),
        (PassLeadership, "pass-leadership"),
        (Invite, "invite"),
        (Uninvite, "uninvite"),
        (Accept, "accept"),
        (Reject, "reject"),
        (AddRank, "add-rank"),
        (RenameRank, "rename-rank"),
        (SetGoal, "goal"),
        (RankUp, "rank-up"),
        (RankDown, "rank-down"),
        (RemoveRank, "remove-rank"),
        (DepositGold, "deposit"),
        (WithdrawGold, "withdraw"),
        (DeclareWar, "declare-war"),
        (ViewEnemy, "view-enemy"),
        (Surrender, "surrender"),
        (AcceptWar, "accept-war"),
        (ChangeTerms, "change-terms"),
        (RefuseWar, "refuse-war"),
        (CancelWar, "cancel-war"),
        (Announce, "announce"),
        (ChangeEvent, "change-event"),
        (CancelEvent, "cancel-event"),
        (ViewEventGuild, "view-event-guild"),
        (ViewGuild, "view-guild"),
        (Apply, "apply"),
        (DeclareOn, "declare-on"),
        (ApplyToPage, "apply-to-page"),
        (SaveMotto, "save-motto"),
        (SaveDescription, "save-description"),
        (ChangeEmblem, "change-emblem"),
        (TakeApplications, "take-applications"),
        (Disband, "disband"),
    ];

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, own)| *own == name).map(|(deed, _)| *deed)
    }

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(deed, _)| *deed == self).map_or("", |(_, name)| name)
    }
}

/// What is chosen in each list, by its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Chosen {
    pub invitation: u32,
    pub application: u32,
    pub guild: u32,
    pub member: u32,
    pub invited: u32,
    pub applied: u32,
    pub rank: u32,
    pub war: u32,
    pub event: u32,
    /// What was typed to be moved to the bank or from it.
    pub gold: u64,
}

impl Chosen {
    pub fn invitation<'a>(&self, known: &'a Known) -> Option<&'a GuildInvitation> {
        known.own.as_ref()?.invitations.iter().find(|one| one.guild == self.invitation)
    }

    pub fn application<'a>(&self, known: &'a Known) -> Option<&'a GuildInvitation> {
        known.own.as_ref()?.applications.iter().find(|one| one.guild == self.application)
    }

    pub fn guild<'a>(&self, known: &'a Known) -> Option<&'a Guild> {
        known.guilds.as_ref()?.entries.iter().find(|one| one.id == self.guild)
    }

    pub fn member<'a>(&self, known: &'a Known) -> Option<&'a Member> {
        known.members.as_ref()?.entries.iter().find(|one| one.who.id == self.member)
    }

    pub fn invited<'a>(&self, known: &'a Known) -> Option<&'a Candidate> {
        known.invited.as_ref()?.entries.iter().find(|one| one.id == self.invited)
    }

    pub fn applied<'a>(&self, known: &'a Known) -> Option<&'a Candidate> {
        known.applied.as_ref()?.entries.iter().find(|one| one.id == self.applied)
    }

    pub fn rank<'a>(&self, known: &'a Known) -> Option<&'a GuildRank> {
        known.joined()?.ranks.iter().find(|one| one.id == self.rank)
    }

    pub fn war<'a>(&self, known: &'a Known) -> Option<&'a GuildWar> {
        known.wars.iter().find(|one| one.id == self.war)
    }

    pub fn offer<'a>(&self, known: &'a Known) -> Option<&'a WarOffer> {
        known.offers.iter().find(|one| one.id == self.war)
    }

    pub fn event<'a>(&self, known: &'a Known) -> Option<&'a GuildEvent> {
        let own = known.events.iter().flat_map(|list| &list.entries);
        own.chain(known.public_events.iter().flat_map(|list| &list.entries)).find(|one| one.id == self.event)
    }

    /// The one that is chosen, when the guild of the character announced it.
    pub fn own_event<'a>(&self, known: &'a Known) -> Option<&'a GuildEvent> {
        known.events.as_ref()?.entries.iter().find(|one| one.id == self.event)
    }
}

/// Why it is not possible now, by the name of the text in `guild.why`.
type Why = Option<&'static str>;

fn when(is: bool, why: &'static str) -> Why {
    is.then_some(why)
}

impl Known {
    fn only_leader(&self) -> Why {
        when(self.level() != RankLevel::Leader, "only-leader")
    }

    fn only_officers(&self) -> Why {
        when(self.level() == RankLevel::Member, "only-officers")
    }

    /// What a new guild asks for, and whether the character has it.
    pub fn needs(&self) -> [(&'static str, u64, bool); 3] {
        let own = self.own.as_ref();
        let has = |is: &dyn Fn(&kinetix_protocol::OwnGuild) -> bool| own.is_some_and(is);
        let [level, premium, cost] = ["level", "premium", "cost"].map(|rule| self.rule(rule));
        [
            ("level", level, has(&|own| u64::from(own.level) >= level)),
            ("premium", premium, premium == 0 || has(&|own| own.is_premium)),
            ("cost", cost, has(&|own| own.gold >= cost)),
        ]
    }

    fn why_not_apply(&self, guild: Option<&Guild>) -> Why {
        let Some(guild) = guild else { return Some("choose-guild") };
        if self.joined().is_some() {
            return Some("has-guild");
        }
        if self.rule("applications") != 1 || !guild.takes_applications {
            return Some("no-applications");
        }
        let mut sent = self.own.iter().flat_map(|own| &own.applications);
        sent.find_map(|one| match one.refused_at {
            0 => Some("already-applied"),
            _ => when(one.guild == guild.id, "applied-too-soon"),
        })
    }

    fn why_no_war(&self, guild: Option<&Guild>) -> Why {
        let Some(guild) = guild else { return Some("choose-guild") };
        let is_own = self.guild().is_some_and(|own| own.id == guild.id);
        when(self.rule("wars") != 1, "no-wars").or(when(is_own, "own-guild")).or(self.only_leader())
    }

    /// What can be done with somebody of the guild.
    pub fn why_not_member(&self, deed: Deed, member: Option<&Member>) -> Why {
        let Some(member) = member else { return Some("choose-member") };
        let not_below = when(!self.is_below(member), "not-below");
        match deed {
            GiveRank => not_below.or(when(self.given_ranks().is_empty(), "no-rank-to-give")),
            GiveTitle => self.only_leader(),
            Exclude => self.only_officers().or(not_below),
            Hold => when(self.rule("promotion") != 1, "no-promotion")
                .or(self.only_leader())
                .or(when(member.level != RankLevel::Member, "only-members-promoted")),
            _ => {
                let is_own = self.own.as_ref().is_some_and(|own| own.id == member.who.id);
                self.only_leader().or(when(is_own, "already-leader"))
            }
        }
    }

    fn why_not_rank(&self, deed: Deed, rank: Option<&GuildRank>) -> Why {
        if let Some(why) = self.only_leader() {
            return Some(why);
        }
        let ranks = self.joined().map(|joined| joined.ranks.as_slice()).unwrap_or_default();
        if deed == AddRank {
            return when(ranks.len() >= MOST_RANKS, "too-many-ranks");
        }
        let Some(rank) = rank else { return Some("choose-rank") };
        let beside = |step: isize| {
            let place = self.place_of(rank.id).and_then(|place| place.checked_add_signed(step));
            match place.and_then(|place| ranks.get(place)) {
                None => Some("rank-at-end"),
                Some(other) => when(other.level != rank.level, "rank-order"),
            }
        };
        match deed {
            SetGoal => when(self.rule("promotion") != 1, "no-promotion")
                .or(when(rank.level != RankLevel::Member, "no-goal-for-officers")),
            RankUp => beside(-1),
            RankDown => beside(1),
            RemoveRank => when(rank.members > 0, "rank-in-use")
                .or(when(ranks.iter().filter(|one| one.level == rank.level).count() == 1, "last-rank")),
            _ => None,
        }
    }

    fn why_not_war(&self, deed: Deed, chosen: Chosen) -> Why {
        let (war, offer) = (chosen.war(self), chosen.offer(self));
        let is_our_turn = offer.is_some_and(|offer| offer.is_own_turn && !offer.is_accepted);
        match deed {
            ViewEnemy => when(war.is_none() && offer.is_none(), "choose-war"),
            DeclareWar => self.only_leader(),
            Surrender => self.only_leader().or(when(war.is_none(), "choose-war")),
            CancelWar => {
                self.only_leader().or(when(offer.is_none(), "choose-offer")).or(when(is_our_turn, "refuse-instead"))
            }
            _ => self.only_leader().or(when(offer.is_none(), "choose-offer")).or(when(!is_our_turn, "not-your-turn")),
        }
    }

    /// Only what can be known here. The server decides, and may find another reason.
    pub fn why_not(&self, deed: Deed, chosen: Chosen) -> Why {
        match deed {
            Join | Decline | ViewInvitation => when(chosen.invitation(self).is_none(), "choose-guild"),
            ViewApplication => when(chosen.application(self).is_none(), "choose-guild"),
            Withdraw => match chosen.application(self) {
                None => Some("choose-guild"),
                Some(one) => when(one.refused_at > 0, "already-rejected"),
            },
            Found => when(!self.needs().iter().all(|(_, _, is_met)| *is_met), "needs"),
            ChooseEmblem | Vote => None,
            Leave => when(self.level() == RankLevel::Leader, "is-leader"),
            GiveRank | GiveTitle | Hold | Exclude | PassLeadership => self.why_not_member(deed, chosen.member(self)),
            Invite => {
                let is_closed = self.joined().is_some_and(|joined| joined.is_closed_by_war);
                self.only_officers().or(when(is_closed, "at-war"))
            }
            Uninvite => self.only_officers().or(when(chosen.invited(self).is_none(), "choose-character")),
            Accept | Reject => self.only_officers().or(when(chosen.applied(self).is_none(), "choose-character")),
            AddRank | RenameRank | SetGoal | RankUp | RankDown | RemoveRank => {
                self.why_not_rank(deed, chosen.rank(self))
            }
            DepositGold => {
                let has = self.own.as_ref().map_or(0, |own| own.gold);
                when(chosen.gold == 0, "no-amount").or(when(chosen.gold > has, "gold"))
            }
            WithdrawGold => {
                let has = self.joined().map_or(0, |joined| joined.gold);
                self.only_officers().or(when(chosen.gold == 0, "no-amount")).or(when(chosen.gold > has, "gold"))
            }
            DeclareWar | ViewEnemy | Surrender | AcceptWar | ChangeTerms | RefuseWar | CancelWar => {
                self.why_not_war(deed, chosen)
            }
            Announce => {
                let total = self.events.as_ref().map_or(0, |list| list.total);
                self.only_officers().or(when(u64::from(total) >= self.rule("maximum-events"), "too-many"))
            }
            ChangeEvent | CancelEvent => {
                self.only_officers().or(when(chosen.own_event(self).is_none(), "choose-own-event"))
            }
            ViewEventGuild => when(chosen.event(self).is_none(), "choose-event"),
            ViewGuild => when(chosen.guild(self).is_none(), "choose-guild"),
            Apply => self.why_not_apply(chosen.guild(self)),
            DeclareOn => self.why_no_war(chosen.guild(self)),
            ApplyToPage => self.why_not_apply(self.page.as_ref().map(|page| &page.guild)),
            SaveMotto => self.only_officers(),
            TakeApplications => self.only_officers().or(when(self.rule("applications") != 1, "no-applications-here")),
            SaveDescription | ChangeEmblem | Disband => self.only_leader(),
        }
    }
}
