// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How strong a character is, with where each part of it comes from. Fractions are parts of one: 0.05 is 5%.

use super::super::Result;
use crate::bytes::Input;

/// A number by the element that it is for.
pub type ElementParts = Vec<(u8, f64)>;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Offence {
    /// All of it, and then what is from the character, the equipment, the imbuements, the wheel, the concoctions
    /// and the events.
    pub critical_chance: [f64; 7],
    /// The same without the events.
    pub critical_damage: [f64; 6],
    /// All of it, and then from the equipment, the imbuements, the wheel and the events.
    pub life_leech: [f64; 5],
    pub mana_leech: [f64; 5],
    /// All of it, and then from the equipment, the amplification, the events and the calendar.
    pub onslaught: [f64; 5],
    pub cleave: f64,
    /// For each distance, from 1.
    pub perfect_shot: [u16; 7],
    /// All of it, and then from the level and from the wheel.
    pub flat_bonus: [u16; 3],
    /// All of it, and then from the flat bonus and from the equipment.
    pub attack: [u16; 3],
    pub skill: OfSkill,
    /// From the way that it fights.
    pub tactics: i16,
    pub element: u8,
    /// How much of the attack is of another element, and which.
    pub converted: (f64, u8),
    /// For each distance, in squares.
    pub accuracy: Vec<(u8, f64)>,
    pub against: Against,
    /// The chance and the damage of critical hits by element, and then of runes and of common attacks.
    pub chance_of: (ElementParts, f64, f64),
    pub damage_of: (ElementParts, f64, f64),
    pub life_on_hit: u16,
    pub mana_on_hit: u16,
    pub life_on_kill: u16,
    pub mana_on_kill: u16,
    /// Added to common attacks, to spells and to healing, as a part of a skill.
    pub of_skills: [Vec<OfSkill>; 3],
    /// More damage to who has almost all of its life, and to who has almost none.
    pub alpha: f64,
    pub omega: f64,
    pub penetration: f64,
    pub pierce: ElementParts,
}

/// More damage to some creatures.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Against {
    pub powerful: f64,
    pub beasts: Vec<(String, f64)>,
}

/// What comes from a skill, numbered as in the page of the skills.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OfSkill {
    pub skill: u8,
    pub part: f64,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Defence {
    /// All of it, and then from the equipment, the amplification, the events, the wheel and the calendar.
    pub dodge: [f64; 6],
    /// All that is added to the magic shield, and then as a number and as a part.
    pub magic_shield: (u32, u16, f64),
    pub reflection: u16,
    pub armor: u16,
    pub mantra: u16,
    /// All of it, and then from the equipment.
    pub defense: [u16; 2],
    pub skill: OfSkill,
    pub from_wheel: u16,
    /// All of it, and then from the equipment, the defence, the skill and the wheel.
    pub mitigation: [f64; 5],
    pub resistances: Vec<Resistance>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resistance {
    pub element: u8,
    pub part: f64,
}

/// A spell that is better for this character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Augment {
    pub spell: u16,
    /// What of it is better.
    pub kind: u8,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Miscellany {
    /// All of it, and then from the equipment, the amplification, the wheel, the events and the calendar.
    pub momentum: [f64; 6],
    /// The same without the wheel.
    pub transcendence: [f64; 5],
    /// All of it, and then from the equipment, the events and the calendar.
    pub amplification: [f64; 4],
    /// How many it has, and how many there are.
    pub blessings: (u8, u8),
    /// What was drunk and what has to wait, each with its seconds.
    pub concoctions: Vec<(u16, u32)>,
    pub waits: Vec<(u16, u32)>,
    /// From the mastery of the weapon, from the wheel and from the equipment.
    pub augments: [Vec<Augment>; 3],
}

impl Input<'_> {
    fn decimals<const N: usize>(&mut self) -> Result<[f64; N]> {
        let mut all = [0.0; N];
        for one in &mut all {
            *one = self.decimal()?;
        }
        Ok(all)
    }

    fn numbers<const N: usize>(&mut self) -> Result<[u16; N]> {
        let mut all = [0; N];
        for one in &mut all {
            *one = self.u16()?;
        }
        Ok(all)
    }

    fn by_element(&mut self) -> Result<ElementParts> {
        self.few(|input| Ok((input.u8()?, input.decimal()?)))
    }

    fn of_skill(&mut self) -> Result<OfSkill> {
        Ok(OfSkill { skill: self.u8()?, part: self.decimal()?, amount: self.decimal()? })
    }

    pub(super) fn offence(&mut self) -> Result<Offence> {
        let mut page = Offence {
            critical_chance: self.decimals()?,
            critical_damage: self.decimals()?,
            life_leech: self.decimals()?,
            mana_leech: self.decimals()?,
            onslaught: self.decimals()?,
            cleave: self.decimal()?,
            perfect_shot: self.numbers()?,
            flat_bonus: self.numbers()?,
            attack: self.numbers()?,
            ..Offence::default()
        };
        page.skill.skill = self.u8()?;
        page.skill.amount = self.u16()?.cast_signed().into();
        (page.tactics, page.element) = (self.u16()?.cast_signed(), self.u8()?);
        page.converted = (self.decimal()?, self.u8()?);
        page.accuracy = self.by_element()?;
        page.against =
            Against { powerful: self.decimal()?, beasts: self.many(|input| Ok((input.text()?, input.decimal()?)))? };
        page.chance_of = (self.by_element()?, self.decimal()?, self.decimal()?);
        page.damage_of = (self.by_element()?, self.decimal()?, self.decimal()?);
        (page.life_on_hit, page.mana_on_hit) = (self.u16()?, self.u16()?);
        (page.life_on_kill, page.mana_on_kill) = (self.u16()?, self.u16()?);
        for of_skill in &mut page.of_skills {
            *of_skill = self.few(Self::of_skill)?;
        }
        (page.alpha, page.omega, page.penetration) = (self.decimal()?, self.decimal()?, self.decimal()?);
        page.pierce = self.by_element()?;
        Ok(page)
    }

    pub(super) fn defence(&mut self) -> Result<Defence> {
        let mut page = Defence {
            dodge: self.decimals()?,
            magic_shield: (self.u32()?, self.u16()?, self.decimal()?),
            reflection: self.u16()?,
            armor: self.u16()?,
            mantra: self.u16()?,
            defense: self.numbers()?,
            ..Defence::default()
        };
        page.skill.skill = self.u8()?;
        page.skill.amount = self.u16()?.cast_signed().into();
        (page.from_wheel, page.mitigation) = (self.u16()?, self.decimals()?);
        page.resistances = self.few(|input| {
            // What it protects from, which here is always the damage.
            input.u8()?;
            Ok(Resistance { element: input.u8()?, part: input.decimal()? })
        })?;
        Ok(page)
    }

    pub(super) fn miscellany(&mut self) -> Result<Miscellany> {
        // ASSUMED(15.40): the larger number is the thing and the other its seconds, as Canary sends them.
        let timed = |input: &mut Self| Ok((input.u32()? as u16, input.u32()?));
        let augment =
            |input: &mut Self| Ok(Augment { spell: input.u16()?, kind: input.u8()?, amount: input.decimal()? });
        Ok(Miscellany {
            momentum: self.decimals()?,
            transcendence: self.decimals()?,
            amplification: self.decimals()?,
            blessings: (self.u8()?, self.u8()?),
            concoctions: self.few(timed)?,
            waits: self.few(timed)?,
            augments: [self.few(augment)?, self.few(augment)?, self.few(augment)?],
        })
    }
}
