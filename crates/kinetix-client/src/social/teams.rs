// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The two pages of the Social window about doing something together: the teams of others, which the player may ask to
//! join, and the one of the player.

mod choice;
mod goals;
mod shown;
#[cfg(test)]
mod tests;

use kinetix_protocol::{ListedTeam, Message, OwnTeam, TeamGoal, TeamNews, TeamRequest, TeamStatus, TeamTerms};
use kinetix_ui::Value;

use crate::account;
use crate::analysers::is_in_party;
use crate::game::Game;
use crate::stage::Stage;
use choice::{Clock, Filter};
use goals::Named;

pub const JOIN: &str = "join";
pub const ASSEMBLE: &str = "assemble";
/// What is shown.
const DATA: &str = "teams";
/// What the player chose or pressed.
const CHOICE: &str = "team-choice";
/// The minutes after the chosen hour that are good too.
const OFFSETS: [&str; 8] = ["0", "15", "30", "60", "120", "180", "360", "720"];
const SOUGHT: &str = "team-choice.join";
const SETTINGS: &str = "team-choice.assemble";

#[derive(Default)]
pub struct Teams {
    /// The page that is seen, if it is one of these.
    page: Option<&'static str>,
    listed: Vec<ListedTeam>,
    own: Option<OwnTeam>,
    /// What the server told last of the own team, to change only what is new in the fields.
    told: Option<TeamTerms>,
    /// The choices while the window is closed: they stay until the character leaves.
    kept: Value,
    filter: Filter,
    sought_at: Clock,
    starts_at: Clock,
    goals: Vec<(TeamGoal, Named)>,
    /// What the list of the goals is made for.
    goal_filter: ([bool; 4], String),
    language: String,
    has_premium: bool,
    in_party: bool,
    is_stale: bool,
}

fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    stage.take(&format!("{CHOICE}.{name}"))
}

/// The name of the character of the player.
fn own_name(game: &Game) -> Option<&str> {
    game.state.creatures().get(game.own()?).map(|own| &*own.name)
}

impl Teams {
    pub fn hear(&mut self, message: &Message) {
        let Message::Teams(news) = message else { return };
        match &**news {
            TeamNews::Own(team) => self.own.clone_from(team),
            TeamNews::Listed(teams) => self.listed.clone_from(teams),
            // What is seen stays.
            TeamNews::TooOften => {}
        }
        self.is_stale = true;
    }

    /// The window was closed.
    pub fn leave(&mut self, stage: &mut Stage) {
        if stage.value(CHOICE) != Value::Nil && self.page.is_some() {
            self.kept = stage.value(CHOICE);
        }
        self.page = None;
        for path in [DATA, CHOICE] {
            stage.change(path, Value::Nil);
        }
    }

    /// Returns what to ask the server for. `page` is the one of the window.
    pub fn update(&mut self, page: &str, game: &Game, stage: &mut Stage) -> Vec<TeamRequest> {
        let page = [JOIN, ASSEMBLE].into_iter().find(|known| *known == page);
        let mut requests = Vec::new();
        if page != self.page {
            if self.page.is_none() {
                Self::offer(stage);
                self.begin(game, stage);
                self.goal_filter = Default::default();
            } else if page.is_none() {
                self.leave(stage);
            }
            self.page = page;
            self.is_stale = true;
            requests.extend(page.map(|page| if page == JOIN { TeamRequest::All } else { TeamRequest::Own }));
        }
        if self.page.is_none() {
            return requests;
        }
        let (has_premium, in_party) = (game.state.standing().has_premium, is_in_party(&game.state));
        let is_translated = self.language == stage.interface.language();
        self.is_stale |= (has_premium, in_party) != (self.has_premium, self.in_party) || !is_translated;
        (self.has_premium, self.in_party) = (has_premium, in_party);
        if !is_translated {
            stage.interface.language().clone_into(&mut self.language);
            self.goals = goals::all(game, stage);
            self.goal_filter = Default::default();
        }
        self.fill(stage);
        self.follow(stage);
        requests.extend(self.obey(game, stage));
        if std::mem::take(&mut self.is_stale) {
            shown::show(self, game, stage);
        }
        requests
    }

    /// The choices of before, or the first ones.
    fn begin(&mut self, game: &Game, stage: &mut Stage) {
        let kept = std::mem::take(&mut self.kept);
        if kept != Value::Nil {
            stage.change(CHOICE, kept);
            return;
        }
        let standing = game.state.standing();
        let [hour, minute] = Clock::of(None).shown();
        let sought = [
            ("level", choice::written(game.state.player().level)),
            ("vocations", choice::boxes(choice::bit_of(standing.vocation))),
            ("kinds", choice::every_kind()),
            ("least", "".into()),
            ("most", "".into()),
            ("start", "chosen".into()),
            ("later", "0".into()),
            ("search", "".into()),
            hour.clone(),
            minute.clone(),
        ];
        let settings = [
            ("least", "".into()),
            ("most", "".into()),
            ("vocations", choice::boxes(u8::MAX)),
            ("kinds", choice::every_kind()),
            ("size", "".into()),
            ("free", "".into()),
            ("start", "now".into()),
            ("search", "".into()),
            ("brings-party", true.into()),
            hour,
            minute,
        ];
        let settings = Value::map(settings);
        stage.change(CHOICE, Value::map([(JOIN, Value::map(sought)), (ASSEMBLE, settings)]));
    }

    /// What the fields offer, which never changes.
    fn offer(stage: &mut Stage) {
        let list = |last: usize, by: usize| {
            let numbers = (0..last).step_by(by).map(|number| format!("{number:02}").into());
            Value::List(std::iter::once(choice::NO_TIME.into()).chain(numbers).collect())
        };
        let offsets = Value::List(OFFSETS.map(Value::from).into());
        stage.change(DATA, Value::map([("hours", list(24, 1)), ("minutes", list(60, 15)), ("offsets", offsets)]));
    }

    /// Writes in the fields what the server tells of the own team, when it is not what it told before.
    fn fill(&mut self, stage: &mut Stage) {
        let told = self.own.as_ref().map(|own| own.terms);
        if told == self.told {
            return;
        }
        self.told = told;
        let Some(terms) = told else { return };
        self.starts_at = Clock::of(terms.starts);
        let all_if_none = if terms.vocations == 0 { u8::MAX } else { terms.vocations };
        let fields = [
            ("least", choice::written(terms.levels.0)),
            ("most", choice::written(terms.levels.1)),
            ("vocations", choice::boxes(all_if_none)),
            ("size", choice::written(terms.size.unwrap_or_default())),
            ("free", terms.places.map_or_else(|| "".into(), |free| free.to_string().into())),
            ("start", if terms.starts.is_some() { "chosen" } else { "now" }.into()),
        ];
        for (name, value) in fields.into_iter().chain(self.starts_at.shown()) {
            stage.change(&format!("{SETTINGS}.{name}"), value);
        }
    }

    /// The lists and the clocks go after what is chosen.
    fn follow(&mut self, stage: &mut Stage) {
        self.is_stale |= self.sought_at.follow(SOUGHT, stage) | self.starts_at.follow(SETTINGS, stage);
        let filter = Filter::read(SOUGHT, stage);
        if filter != self.filter {
            (self.filter, self.is_stale) = (filter, true);
            stage.change(&format!("{SOUGHT}.chosen"), Value::Nil);
        }
        let kinds = goals::KINDS.map(|kind| choice::has_kind(SETTINGS, kind, stage));
        let goal_filter = (kinds, choice::words(SETTINGS, stage));
        if goal_filter != self.goal_filter {
            self.goal_filter = goal_filter;
            stage.change(&format!("{SETTINGS}.chosen"), Value::Nil);
            shown::show_goals(self, stage);
        }
    }

    fn accepted(&self) -> u16 {
        self.count(TeamStatus::Accepted)
    }

    fn count(&self, status: TeamStatus) -> u16 {
        let members = self.own.iter().flat_map(|own| &own.members);
        members.filter(|member| member.status == status).count().try_into().unwrap_or(u16::MAX)
    }

    fn obey(&mut self, game: &Game, stage: &mut Stage) -> Option<TeamRequest> {
        if take(stage, "refresh").is_some() {
            return Some(TeamRequest::All);
        }
        if take(stage, "share").is_some() {
            // The levels that share the experience are two thirds of the highest one and above.
            let most = u32::from(game.state.player().level) * 6 / 5;
            for (name, level) in [("least", most * 2 / 3), ("most", most)] {
                stage.change(&format!("{SETTINGS}.{name}"), level.to_string().into());
            }
        }
        if let Some(ask) = take(stage, "ask") {
            return self.answer(&ask);
        }
        if take(stage, "unlist").is_some() {
            return self.own.is_some().then_some(TeamRequest::Unlist);
        }
        take(stage, "list")?;
        let goal = match &self.own {
            Some(own) => own.terms.goal,
            None => self.goals.get(stage.number(&format!("{SETTINGS}.chosen"))? as usize)?.0,
        };
        match choice::terms(SETTINGS, &self.starts_at, self.accepted(), stage) {
            Ok(terms) => {
                let brings_party = self.in_party && stage.is_true(&format!("{SETTINGS}.brings-party"));
                Some(TeamRequest::List { terms: TeamTerms { goal, ..terms }, brings_party })
            }
            Err(mistakes) => {
                let why = |it: &choice::Mistake| format!("social.teams.mistakes.{}", it.name());
                let lines: Vec<_> = mistakes.iter().map(|it| stage.interface.translate(&why(it), &[])).collect();
                account::fail_with(stage, &lines.join("\n"));
                None
            }
        }
    }

    /// What was chosen in the menu of a team or of a member. It is seen at once, as in the official client.
    fn answer(&mut self, ask: &Value) -> Option<TeamRequest> {
        let number = ask.get("number")?.number()? as u32;
        let status = match ask.get("what")?.to_string().as_str() {
            "join" => TeamStatus::Pending,
            "leave" => TeamStatus::Outside,
            "accept" => TeamStatus::Accepted,
            "invite" => TeamStatus::Invited,
            "reject" => TeamStatus::Rejected,
            _ => return None,
        };
        self.is_stale = true;
        if matches!(status, TeamStatus::Pending | TeamStatus::Outside) {
            let team = self.listed.iter_mut().find(|team| team.leader == number)?;
            // Who was invited enters at once, and the server tells it.
            team.status = status;
            let is_join = status == TeamStatus::Pending;
            return Some(if is_join { TeamRequest::Join(number) } else { TeamRequest::Leave(number) });
        }
        let members = &mut self.own.as_mut()?.members;
        members.iter_mut().find(|member| member.character == number)?.status = status;
        Some(TeamRequest::Judge { character: number, status })
    }
}
