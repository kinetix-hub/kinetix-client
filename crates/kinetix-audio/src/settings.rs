// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player wants to hear, and which of it each sound is.

use kinetix_assets::SoundKind;
use kinetix_core::SoundSource;

/// Sounds that share a volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Only follows the volume of everything.
    World,
    Own,
    Others,
    Creatures,
    Ambience,
    Items,
    Events,
    Interface,
    Music,
}

impl Group {
    pub const ALL: [Self; 9] = [
        Self::World,
        Self::Own,
        Self::Others,
        Self::Creatures,
        Self::Ambience,
        Self::Items,
        Self::Events,
        Self::Interface,
        Self::Music,
    ];
}

/// Where in the chat something was said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chat {
    Party,
    Guild,
    /// A private message for who has no tab of it.
    Local,
    Private,
    Npc,
    Global,
    TeamFinder,
}

/// The fight of the player, or of the others. All volumes go from 0 to 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Battle {
    pub volume: f32,
    /// Without it, none of the three below is heard.
    pub spells: bool,
    pub attack: bool,
    pub healing: bool,
    pub support: bool,
    pub weapons: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CreatureSounds {
    pub volume: f32,
    pub noises: bool,
    pub deaths: bool,
    pub attacks: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChatSounds {
    /// Without it, none of the others is heard.
    pub shown: bool,
    pub party: bool,
    pub guild: bool,
    pub local: bool,
    pub private: bool,
    pub npcs: bool,
    pub global: bool,
    pub team_finder: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Settings {
    /// Of everything.
    pub master: f32,
    pub own: Battle,
    pub others: Battle,
    pub creatures: CreatureSounds,
    pub ambience: f32,
    pub items: f32,
    pub food: bool,
    pub moved_items: bool,
    pub events: f32,
    pub music: f32,
    /// The music of the login.
    pub anthem: bool,
    pub interface: f32,
    pub interactions: bool,
    pub party: bool,
    pub vip: bool,
    pub raids: bool,
    pub game_messages: bool,
    pub chat: ChatSounds,
}

impl Settings {
    /// How loud a group is in the end.
    pub fn volume(&self, group: Group) -> f32 {
        let own = match group {
            Group::World => 1.0,
            Group::Own => self.own.volume,
            Group::Others => self.others.volume,
            Group::Creatures => self.creatures.volume,
            Group::Ambience => self.ambience,
            Group::Items => self.items,
            Group::Events => self.events,
            Group::Interface => self.interface,
            Group::Music => self.music,
        };
        (own * self.master).clamp(0.0, 1.0)
    }

    pub fn is_heard(&self, group: Group) -> bool {
        self.volume(group) > 0.0
    }

    /// Which volume a sound follows. `None` when the player does not want it.
    pub fn group_of(&self, kind: SoundKind, source: SoundSource, chat: Option<Chat>) -> Option<Group> {
        use SoundKind as Kind;
        let (group, is_wanted) = match kind {
            Kind::Unknown => (Group::World, true),
            Kind::SpellAttack | Kind::SpellHealing | Kind::SpellSupport | Kind::Spell | Kind::Weapon => match source {
                SoundSource::World => (Group::World, true),
                SoundSource::Own => (Group::Own, self.own.wants(kind)),
                SoundSource::OtherPlayer => (Group::Others, self.others.wants(kind)),
                SoundSource::Creature => (Group::Creatures, self.creatures.attacks),
            },
            Kind::CreatureNoise => (Group::Creatures, self.creatures.noises),
            Kind::CreatureDeath => (Group::Creatures, self.creatures.deaths),
            Kind::CreatureAttack => (Group::Creatures, self.creatures.attacks),
            Kind::Ambience => (Group::Ambience, true),
            Kind::Food => (Group::Items, self.food),
            Kind::MovedItem => (Group::Items, self.moved_items),
            Kind::Event => (Group::Events, true),
            Kind::Interface => (Group::Interface, self.interactions),
            Kind::Whispered => (Group::Interface, self.chat.wants(Some(Chat::Local))),
            Kind::ChatLine => (Group::Interface, self.chat.wants(chat)),
            Kind::Party => (Group::Interface, self.party),
            Kind::Vip => (Group::Interface, self.vip),
            Kind::Raid => (Group::Interface, self.raids),
            Kind::GameMessage => (Group::Interface, self.game_messages),
        };
        (is_wanted && self.is_heard(group)).then_some(group)
    }
}

impl Battle {
    fn wants(&self, kind: SoundKind) -> bool {
        match kind {
            SoundKind::Weapon => self.weapons,
            SoundKind::SpellAttack => self.spells && self.attack,
            SoundKind::SpellHealing => self.spells && self.healing,
            SoundKind::SpellSupport => self.spells && self.support,
            _ => self.spells && (self.attack || self.healing || self.support),
        }
    }
}

impl ChatSounds {
    fn wants(&self, chat: Option<Chat>) -> bool {
        self.shown
            && match chat {
                Some(Chat::Party) => self.party,
                Some(Chat::Guild) => self.guild,
                Some(Chat::Local) => self.local,
                Some(Chat::Private) => self.private,
                Some(Chat::Npc) => self.npcs,
                Some(Chat::Global) => self.global,
                Some(Chat::TeamFinder) => self.team_finder,
                None => true,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Settings {
        let battle = Battle { volume: 1.0, spells: true, attack: true, healing: true, support: true, weapons: true };
        Settings {
            master: 1.0,
            own: battle,
            others: battle,
            creatures: CreatureSounds { volume: 1.0, noises: true, deaths: true, attacks: true },
            chat: ChatSounds { shown: true, guild: true, local: true, ..ChatSounds::default() },
            interface: 0.5,
            interactions: true,
            ..Settings::default()
        }
    }

    #[test]
    fn who_makes_a_sound_changes_which_volume_it_follows() {
        let settings = all();
        let of = |kind, source| settings.group_of(kind, source, None);
        assert_eq!(of(SoundKind::Weapon, SoundSource::Own), Some(Group::Own));
        assert_eq!(of(SoundKind::Weapon, SoundSource::OtherPlayer), Some(Group::Others));
        assert_eq!(of(SoundKind::Spell, SoundSource::Creature), Some(Group::Creatures));
        assert_eq!(of(SoundKind::SpellAttack, SoundSource::World), Some(Group::World));
        // A death is of the creatures, whoever the server says.
        assert_eq!(of(SoundKind::CreatureDeath, SoundSource::Own), Some(Group::Creatures));
        // The volume of the ambience is zero.
        assert_eq!(of(SoundKind::Ambience, SoundSource::World), None);
    }

    #[test]
    fn a_spell_needs_its_own_box_and_the_one_of_all_spells() {
        let mut settings = all();
        settings.own.healing = false;
        let heard = |settings: &Settings, kind| settings.group_of(kind, SoundSource::Own, None).is_some();
        assert!(!heard(&settings, SoundKind::SpellHealing));
        assert!(heard(&settings, SoundKind::SpellAttack) && heard(&settings, SoundKind::Spell));
        settings.own.spells = false;
        assert!(!heard(&settings, SoundKind::SpellAttack) && !heard(&settings, SoundKind::Spell));
        assert!(heard(&settings, SoundKind::Weapon));
    }

    #[test]
    fn each_channel_of_the_chat_has_its_box() {
        let mut settings = all();
        let heard = |settings: &Settings, chat| settings.group_of(SoundKind::ChatLine, SoundSource::Own, chat);
        assert_eq!(heard(&settings, Some(Chat::Guild)), Some(Group::Interface));
        assert_eq!(heard(&settings, Some(Chat::Global)), None);
        assert!(settings.group_of(SoundKind::Whispered, SoundSource::Own, None).is_some());
        settings.chat.shown = false;
        assert_eq!(heard(&settings, Some(Chat::Guild)), None);
    }

    #[test]
    fn everything_follows_the_volume_of_everything() {
        let settings = Settings { master: 0.5, ..all() };
        assert_eq!((settings.volume(Group::Interface), settings.volume(Group::World)), (0.25, 0.5));
        let off = Settings { master: 0.0, ..all() };
        assert!(Group::ALL.into_iter().all(|group| !off.is_heard(group)));
    }
}
