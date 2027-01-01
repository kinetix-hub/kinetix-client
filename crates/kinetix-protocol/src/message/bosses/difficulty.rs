// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How hard the fight with a boss will be: the leader of the team chooses it, and the others see what is chosen.

use super::{MessageProblem, Result};
use crate::bytes::Input;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DifficultyNews {
    Asked(Box<DifficultyQuestion>),
    /// What was chosen is now this.
    Changed(Difficulty),
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DifficultyQuestion {
    /// Every answer has to tell it.
    pub number: u32,
    /// This player is the one who chooses.
    pub leads: bool,
    pub race: u16,
    pub least: u16,
    /// The hardest one that can be chosen.
    pub most: u16,
    /// The hardest one of this player.
    pub own_most: u16,
    /// For who had no luck until now, in thousandths of a percent.
    pub luck_bonus: u32,
    /// The names of the players, the leader first. Empty where there is nobody.
    pub team: [String; 5],
    pub chosen: Difficulty,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Difficulty {
    pub level: u16,
    /// What makes the fight harder.
    pub against: Vec<String>,
    /// What the players get for it.
    pub rewards: Vec<String>,
}

impl Input<'_> {
    pub(super) fn difficulty_news(&mut self) -> Result<DifficultyNews> {
        Ok(match self.u8()? {
            0 => DifficultyNews::Asked(Box::new(DifficultyQuestion {
                number: self.u32()?,
                leads: !self.flag()?,
                race: self.u16()?,
                least: self.u16()?,
                most: self.u16()?,
                own_most: self.u16()?,
                luck_bonus: self.u32()?,
                team: [self.text()?, self.text()?, self.text()?, self.text()?, self.text()?],
                chosen: self.difficulty()?,
            })),
            1 => DifficultyNews::Closed,
            2 => DifficultyNews::Changed(self.difficulty()?),
            other => {
                return Err(MessageProblem::Value { what: "the news of a difficulty", value: other.into() });
            }
        })
    }

    fn difficulty(&mut self) -> Result<Difficulty> {
        let level = self.u16()?;
        let mut texts = || (0..self.u8()?).map(|_| Ok(self.text()?)).collect::<Result<_>>();
        Ok(Difficulty { level, against: texts()?, rewards: texts()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes::Output;

    fn read(out: Output) -> Result<DifficultyNews> {
        let bytes = out.done();
        let mut input = Input::new(&bytes);
        let news = input.difficulty_news()?;
        assert!(input.left().is_empty(), "{:?}", input.left());
        Ok(news)
    }

    fn chosen(out: Output, level: u16) -> Output {
        out.u16(level).u8(2).text("Hits harder").text("Lives longer").u8(1).text("More loot")
    }

    #[test]
    fn a_question_has_the_team_and_what_is_chosen() {
        let out = Output::default().u8(0).u32(70_000).u8(0).u16(2700).u16(0).u16(9).u16(7).u32(12_500);
        let out = ["A", "B", "", "", ""].into_iter().fold(out, Output::text);
        let Ok(DifficultyNews::Asked(asked)) = read(chosen(out, 3)) else { panic!() };
        assert_eq!((asked.number, asked.leads, asked.race, asked.luck_bonus), (70_000, true, 2700, 12_500));
        assert_eq!((asked.least, asked.most, asked.own_most), (0, 9, 7));
        assert_eq!(asked.team, ["A", "B", "", "", ""]);
        assert_eq!((asked.chosen.level, asked.chosen.against.len()), (3, 2));
        assert_eq!(asked.chosen.rewards, ["More loot"]);
    }

    #[test]
    fn it_changes_and_closes() {
        let Ok(DifficultyNews::Changed(now)) = read(chosen(Output::default().u8(2), 4)) else { panic!() };
        assert_eq!((now.level, now.against.len(), now.rewards.len()), (4, 2, 1));
        assert_eq!(read(Output::default().u8(1)), Ok(DifficultyNews::Closed));
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        assert!(read(Output::default().u8(3)).is_err());
        assert!(read(Output::default().u8(2).u16(1).u8(9)).is_err());
        assert!(read(Output::default().u8(0).u32(1)).is_err());
    }
}
