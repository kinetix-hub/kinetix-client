// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What each button of the window does: it asks the server, opens a question first, or opens a form.

use kinetix_protocol::{GuildEvent, GuildRequest, WarOffer};
use kinetix_ui::Value;

use super::known::Known;
use super::rights::{Chosen, Deed};
use super::shown::list;
use super::{CHOICE, number, put};
use crate::stage::Stage;

/// Longest texts that the server keeps.
const MOST_NAME: u32 = 29;
const MOST_MESSAGE: u32 = 255;
const MOST_RANK: u32 = 30;
/// When members get a rank by themselves, in the order of their numbers.
const GOALS: [&str; 4] = ["never", "days", "level", "points"];
const FIRST_GOAL: u32 = 30;

/// What comes after a button.
pub enum Step {
    Ask(GuildRequest),
    Question(Box<Question>),
    /// For the guild of the character, or for the one that will be founded.
    Emblem {
        is_own: bool,
    },
    /// Without an event, a new one is announced.
    Event(Option<Box<GuildEvent>>),
    /// To answer an offer, or to declare a war to a guild whose name may still be missing.
    War(Option<Box<WarOffer>>, String),
    View(u32),
}

/// How a question is answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Sure,
    /// One line, with this text at first.
    Text {
        first: String,
        most: u32,
    },
    Long,
    /// One of these, by its number, with this one at first.
    Pick {
        rows: Vec<(u32, String)>,
        first: u32,
    },
    /// Whether a member gets ranks by itself.
    Hold {
        first: bool,
    },
    Goal {
        kind: u8,
        amount: u32,
    },
    /// The name of the guild, for what cannot be undone.
    Name,
}

/// Something to know before it is done. It is about `subject` whatever is chosen meanwhile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub deed: Deed,
    subject: u32,
    answer: Answer,
    /// What goes in the text.
    name: String,
    gold: u64,
    /// The one of the character.
    guild: String,
}

fn typed(stage: &Stage, name: &str) -> String {
    stage.text(&format!("{CHOICE}.{name}")).trim().to_owned()
}

/// `None` when what it is about is not there any more.
pub fn step(known: &Known, chosen: Chosen, deed: Deed, stage: &Stage) -> Option<Step> {
    let ask = |what: &str| GuildRequest::new(what);
    let question = |subject: u32, name: &str, answer: Answer| {
        let guild = known.guild().map(|guild| guild.name.clone()).unwrap_or_default();
        Some(Step::Question(Box::new(Question { deed, subject, answer, name: name.to_owned(), gold: 0, guild })))
    };
    let move_rank = |step: isize| {
        let place = known.place_of(chosen.rank)?.checked_add_signed(step)?;
        Some(Step::Ask(ask("move-rank").number(chosen.rank).number(u32::try_from(place).ok()?)))
    };
    let request = match deed {
        Deed::Join => {
            let one = chosen.invitation(known)?;
            return question(one.guild, &one.name, Answer::Sure);
        }
        Deed::Decline => ask("decline").number(chosen.invitation),
        Deed::ViewInvitation => return Some(Step::View(chosen.invitation)),
        Deed::Withdraw => ask("unapply").number(chosen.application),
        Deed::ViewApplication => return Some(Step::View(chosen.application)),
        Deed::Found => {
            let Some(Step::Question(mut asked)) = question(0, &typed(stage, "found.name"), Answer::Sure) else {
                return None;
            };
            asked.gold = known.rule("cost");
            return Some(Step::Question(asked));
        }
        Deed::ChooseEmblem => return Some(Step::Emblem { is_own: false }),
        Deed::Leave => return question(0, "", Answer::Sure),
        Deed::Vote => {
            let joined = known.joined()?;
            return question(0, "", Answer::Pick { rows: joined.vices.clone(), first: joined.vote });
        }
        Deed::GiveRank => {
            let member = chosen.member(known)?;
            let rows = known.given_ranks().iter().map(|rank| (rank.id, rank.name.clone())).collect();
            return question(member.who.id, &member.who.name, Answer::Pick { rows, first: member.rank });
        }
        Deed::GiveTitle => {
            let member = chosen.member(known)?;
            let answer = Answer::Text { first: member.title.clone(), most: MOST_RANK };
            return question(member.who.id, &member.who.name, answer);
        }
        Deed::Hold => {
            let member = chosen.member(known)?;
            return question(member.who.id, &member.who.name, Answer::Hold { first: member.is_held });
        }
        Deed::Exclude | Deed::PassLeadership => {
            let member = chosen.member(known)?;
            let answer = if deed == Deed::Exclude { Answer::Sure } else { Answer::Name };
            return question(member.who.id, &member.who.name, answer);
        }
        Deed::Invite => ask("invite").text(&Some(typed(stage, "name")).filter(|name| !name.is_empty())?),
        Deed::Uninvite => ask("uninvite").number(chosen.invited),
        Deed::Accept => ask("answer").number(chosen.applied).flag(true),
        Deed::Reject => return question(chosen.applied, &chosen.applied(known)?.name, Answer::Sure),
        Deed::AddRank => return question(0, "", Answer::Text { first: String::new(), most: MOST_RANK }),
        Deed::RenameRank => {
            let rank = chosen.rank(known)?;
            return question(rank.id, &rank.name, Answer::Text { first: rank.name.clone(), most: MOST_RANK });
        }
        Deed::SetGoal => {
            let rank = chosen.rank(known)?;
            let (kind, amount) = rank.goal.parts();
            return question(rank.id, &rank.name, Answer::Goal { kind, amount });
        }
        Deed::RankUp => return move_rank(-1),
        Deed::RankDown => return move_rank(1),
        Deed::RemoveRank => return question(chosen.rank, &chosen.rank(known)?.name, Answer::Sure),
        Deed::DepositGold => ask("deposit").number(chosen.gold),
        Deed::WithdrawGold => ask("withdraw").number(chosen.gold),
        Deed::DeclareWar => return Some(Step::War(None, String::new())),
        Deed::DeclareOn => return Some(Step::War(None, chosen.guild(known)?.name.clone())),
        Deed::ChangeTerms => {
            let offer = chosen.offer(known)?;
            return Some(Step::War(Some(Box::new(offer.clone())), offer.name.clone()));
        }
        Deed::ViewEnemy => {
            let of_war = chosen.war(known).map(|war| war.enemy);
            return Some(Step::View(of_war.or_else(|| Some(chosen.offer(known)?.enemy))?));
        }
        Deed::Surrender => return question(chosen.war, &chosen.war(known)?.name, Answer::Name),
        Deed::AcceptWar | Deed::RefuseWar | Deed::CancelWar => {
            let offer = chosen.offer(known)?;
            let Some(Step::Question(mut asked)) = question(offer.id, &offer.name, Answer::Sure) else { return None };
            asked.gold = offer.fee.saturating_add(known.rule("war-cost"));
            return Some(Step::Question(asked));
        }
        Deed::Announce => return Some(Step::Event(None)),
        Deed::ChangeEvent => return Some(Step::Event(Some(Box::new(chosen.own_event(known)?.clone())))),
        Deed::CancelEvent => {
            let event = chosen.own_event(known)?;
            return question(event.id, &event.title, Answer::Sure);
        }
        Deed::ViewEventGuild => return Some(Step::View(chosen.event(known)?.guild)),
        Deed::ViewGuild => return Some(Step::View(chosen.guild)),
        Deed::Apply => return question(chosen.guild, &chosen.guild(known)?.name, Answer::Long),
        Deed::ApplyToPage => {
            let guild = &known.page.as_ref()?.guild;
            return question(guild.id, &guild.name, Answer::Long);
        }
        Deed::SaveMotto => ask("motto").text(&typed(stage, "settings.motto")),
        Deed::SaveDescription => ask("describe").text(&typed(stage, "settings.description")),
        Deed::ChangeEmblem => return Some(Step::Emblem { is_own: true }),
        Deed::TakeApplications => ask("take-applications").flag(!known.guild()?.takes_applications),
        Deed::Disband => return question(0, "", Answer::Name),
    };
    Some(Step::Ask(request))
}

impl Question {
    /// Puts in the fields what they have at first.
    pub fn begin(&self, stage: &mut Stage) {
        let (text, pick, goal, amount) = match &self.answer {
            Answer::Text { first, .. } => (first.as_str(), 0, 0, 0),
            Answer::Pick { first, .. } => ("", *first, 0, 0),
            Answer::Hold { first } => ("", (*first).into(), 0, 0),
            Answer::Goal { kind, amount } => ("", 0, *kind, if *kind == 0 { FIRST_GOAL } else { *amount }),
            Answer::Sure | Answer::Long | Answer::Name => ("", 0, 0, 0),
        };
        let goal = GOALS.get(usize::from(goal)).copied().unwrap_or_default();
        let fields = [("text", text.into()), ("pick", pick.into()), ("goal", goal.into()), ("amount", amount.into())];
        put(stage, &format!("{CHOICE}.answer"), Value::map(fields));
    }

    /// Why it cannot be answered with what is in the fields.
    pub fn why_not(&self, stage: &Stage) -> Option<&'static str> {
        let text = typed(stage, "answer.text");
        match &self.answer {
            Answer::Name => (text != self.guild).then_some("wrong-name"),
            Answer::Text { .. } if self.deed != Deed::GiveTitle => text.is_empty().then_some("rank-name"),
            Answer::Pick { rows, .. } => {
                let pick = self.pick(stage);
                (!rows.iter().any(|(number, _)| *number == pick)).then_some("nothing-chosen")
            }
            _ => None,
        }
    }

    fn pick(&self, stage: &Stage) -> u32 {
        number(stage, "answer.pick")
    }

    /// `None` when nothing would be another.
    pub fn answered(&self, stage: &Stage) -> Option<GuildRequest> {
        let ask = |what: &str| GuildRequest::new(what);
        let about = |what: &str| ask(what).number(self.subject);
        let (text, pick) = (typed(stage, "answer.text"), self.pick(stage));
        let is_same = match &self.answer {
            Answer::Text { first, .. } => *first == text,
            Answer::Pick { first, .. } => *first == pick,
            Answer::Hold { first } => u32::from(*first) == pick,
            _ => false,
        };
        if is_same {
            return None;
        }
        Some(match self.deed {
            Deed::Join => about("join"),
            Deed::Found => ask("found")
                .text(&self.name)
                .text(&typed(stage, "found.motto"))
                .text(&typed(stage, "found.description"))
                .number(number(stage, "found.emblem")),
            Deed::Leave => ask("leave"),
            Deed::Vote => ask("vote").number(pick),
            Deed::GiveRank => about("give-rank").number(pick),
            Deed::GiveTitle => about("give-title").text(&text),
            Deed::Hold => about("hold-member").number(pick),
            Deed::Exclude => about("exclude"),
            Deed::PassLeadership => about("pass-leadership").text(&text),
            Deed::Reject => about("answer").flag(false),
            Deed::AddRank => ask("add-rank").text(&text),
            Deed::RenameRank => about("rename-rank").text(&text),
            Deed::SetGoal => {
                let goal = typed(stage, "answer.goal");
                let kind = GOALS.iter().position(|name| *name == goal).unwrap_or_default() as u32;
                let amount = if kind == 0 { 0 } else { number(stage, "answer.amount") };
                about("rank-goal").number(kind).number(amount)
            }
            Deed::RemoveRank => about("remove-rank"),
            Deed::Surrender => about("surrender").text(&text),
            Deed::AcceptWar => about("accept-war"),
            Deed::RefuseWar => about("refuse-war"),
            Deed::CancelWar => about("cancel-war"),
            Deed::CancelEvent => about("cancel-event"),
            Deed::Apply | Deed::ApplyToPage => about("apply").text(&text),
            Deed::Disband => ask("disband").text(&text),
            _ => return None,
        })
    }

    pub fn shown(&self) -> Value {
        let row =
            |(number, name): &(u32, String)| Value::map([("number", (*number).into()), ("name", name.as_str().into())]);
        let option = |number: u32, key: &str| Value::map([("number", number.into()), ("key", key.into())]);
        let (kind, most, rows) = match &self.answer {
            Answer::Sure => ("sure", 0, Value::Nil),
            Answer::Text { most, .. } => ("text", *most, Value::Nil),
            Answer::Name => ("name", MOST_NAME, Value::Nil),
            Answer::Long => ("long", MOST_MESSAGE, Value::Nil),
            Answer::Pick { rows, .. } => ("pick", 0, list(rows, row)),
            Answer::Hold { .. } => {
                let both = [option(0, "guild.questions.hold-no"), option(1, "guild.questions.hold-yes")];
                ("pick", 0, Value::List(both.into()))
            }
            Answer::Goal { .. } => ("goal", 0, Value::Nil),
        };
        let about = match self.deed {
            Deed::ApplyToPage => "apply",
            Deed::Found if self.gold > 0 => "found-for-gold",
            deed => deed.name(),
        };
        Value::map([
            ("kind", kind.into()),
            ("about", about.into()),
            ("name", self.name.as_str().into()),
            ("guild", self.guild.as_str().into()),
            ("gold", Value::Number(self.gold as f64)),
            ("most", most.into()),
            ("rows", rows),
            ("goals", Value::List(GOALS.into_iter().map(Value::from).collect())),
        ])
    }
}
