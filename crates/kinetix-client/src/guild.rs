// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window of the guilds, which only our server has: the official game runs them on its website. It asks for what
//! is on the screen, asks again when the server says that something changed, and sends what the buttons ask for.

mod deeds;
mod forms;
mod known;
mod rights;
mod shown;

use std::time::{Duration, Instant};

use kinetix_protocol::{GuildAnswer, GuildEvent, GuildRequest, Message, Order, WarOffer};
use kinetix_ui::Value;

use crate::stage::Stage;
use deeds::{Question, Step};
use known::Known;
use rights::{Chosen, Deed};

const WINDOW: &str = "guild";
const PAGE: &str = "guild-page";
const DATA: &str = "guild";
/// What the player does in the windows.
const CHOICE: &str = "guild-choice";
const GUEST_TABS: [&str; 4] = ["home", "search", "found", "events"];
const MEMBER_TABS: [&str; 9] =
    ["overview", "members", "candidates", "ranks", "bank", "wars", "events", "search", "settings"];
/// Many things change at once, and are asked for only once.
const REFRESH: Duration = Duration::from_millis(300);
/// The server answers only so many questions in a while.
const RETRY: Duration = Duration::from_millis(1500);
/// Who types is not done yet.
const SEARCH: Duration = Duration::from_millis(400);
const TOLD: Duration = Duration::from_secs(8);
/// What the server calls the questions. What is refused of them is asked for again, and the player is not told.
const QUESTIONS: [&str; 13] = [
    "open",
    "close",
    "own",
    "list",
    "page",
    "members",
    "invitations",
    "applications",
    "news",
    "wars",
    "past-wars",
    "events",
    "public-events",
];

/// A window over the one of the guilds. There is only one at a time, besides the page of a guild.
enum Dialog {
    Question(Box<Question>),
    Emblem { is_own: bool },
    Event(Option<Box<GuildEvent>>),
    War(Option<Box<WarOffer>>),
}

impl Dialog {
    fn window(&self) -> &'static str {
        match self {
            Self::Question(_) => "guild-question",
            Self::Emblem { .. } => "guild-emblem",
            Self::Event(_) => "guild-event",
            Self::War(_) => "guild-war",
        }
    }
}

/// What decides which entries the server sends.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Filter {
    search: String,
    member_search: String,
    order: String,
    only_open: bool,
}

#[derive(Default)]
pub struct Guilds {
    known: Known,
    is_open: bool,
    /// What was asked for and is still of now.
    asked: Vec<GuildRequest>,
    refresh_at: Option<Instant>,
    filter: Filter,
    /// What is being typed, and since when.
    typing: Option<(Filter, Instant)>,
    dialog: Option<Dialog>,
    /// The guild that is looked at in its own window.
    page_of: Option<u32>,
    is_page_open: bool,
    /// The texts of the guild as the server has them, to know which ones the player is changing.
    texts: Option<[String; 2]>,
    /// The answer to something that was done: its text, whether it is good, and until when it is seen.
    told: Option<(String, bool, Instant)>,
    /// What the player had chosen when everything was shown.
    seen: Value,
    is_stale: bool,
}

impl Guilds {
    pub fn hear(&mut self, message: &Message, now: Instant) {
        let Message::Guild(answer) = message else { return };
        self.is_stale = true;
        match &**answer {
            GuildAnswer::Done(asked) => {
                self.told = Some((format!("guild.done.{asked}"), true, now + TOLD));
                self.refresh(now + REFRESH);
            }
            GuildAnswer::Problem { asked, why } => {
                let is_question = QUESTIONS.contains(&asked.as_str());
                if is_question && why == "busy" {
                    return self.refresh(now + RETRY);
                }
                self.told = Some((format!("guild.why.{why}"), false, now + TOLD));
                if why == "gone" && !is_question {
                    self.refresh(now + REFRESH);
                }
            }
            GuildAnswer::Changed { about_own, guilds } => {
                let is_seen = |guild: &u32| {
                    self.page_of == Some(*guild) || self.known.guild().is_some_and(|own| own.id == *guild)
                };
                // The lists with every guild do not say which ones they have.
                if *about_own || guilds.iter().any(is_seen) || self.shows_others() {
                    self.refresh(now + REFRESH);
                }
            }
            answer => self.known.hear(answer, self.page_of),
        }
    }

    fn shows_others(&self) -> bool {
        matches!(self.seen.get("tab"), Some(Value::Text(tab)) if tab == "search" || tab == "events")
    }

    fn refresh(&mut self, at: Instant) {
        self.refresh_at = Some(self.refresh_at.map_or(at, |own| own.min(at)));
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        self.close_dialogs(stage);
        stage.close(WINDOW);
        for path in [DATA, CHOICE] {
            stage.change(path, Value::Nil);
        }
        *self = Self::default();
    }

    pub fn wake_at(&self) -> Option<Instant> {
        let typed = self.typing.as_ref().map(|(_, since)| *since + SEARCH);
        [self.refresh_at, self.told.as_ref().map(|told| told.2), typed].into_iter().flatten().min()
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: Instant, stage: &mut Stage) -> Vec<Order> {
        let is_on = self.known.is_on();
        if !is_on {
            stage.close(WINDOW);
        }
        let is_open = is_on && stage.interface.is_open(WINDOW);
        let mut requests = Vec::new();
        if is_open != std::mem::replace(&mut self.is_open, is_open) {
            requests.push(GuildRequest::new(if is_open { "open" } else { "close" }));
            if is_open { self.begin(stage) } else { self.end(stage) }
        }
        put(stage, &format!("{DATA}.is-on"), is_on.into());
        let calls = !is_open && self.known.notice.iter().any(|count| *count > 0);
        put(stage, &format!("{DATA}.calls"), calls.into());
        if is_open {
            self.follow_membership(stage);
            self.follow_dialogs(stage);
            requests.extend(self.obey(stage));
            self.follow_filter(now, stage);
            self.follow_pages(stage);
            if self.refresh_at.take_if(|at| *at <= now).is_some() {
                self.asked.clear();
            }
            let wanted = self.wanted(stage);
            requests.extend(wanted.iter().filter(|request| !self.asked.contains(request)).cloned());
            self.asked = wanted;
            if self.told.take_if(|told| told.2 <= now).is_some() {
                self.is_stale = true;
            }
            let chosen = stage.value(CHOICE);
            if std::mem::take(&mut self.is_stale) || self.seen != chosen {
                self.show(stage);
                self.seen = stage.value(CHOICE);
            }
        }
        requests.into_iter().map(Order::AskGuild).collect()
    }

    /// What was chosen stays from one time that the window is open to the next one.
    fn begin(&mut self, stage: &mut Stage) {
        self.is_stale = true;
        if stage.value(CHOICE) != Value::Nil {
            return;
        }
        let found = [
            ("name", "".into()),
            ("motto", "".into()),
            ("description", "".into()),
            ("emblem", forms::FIRST_EMBLEM.number().into()),
        ];
        let first = [
            ("search", "".into()),
            ("member-search", "".into()),
            ("order", "rank".into()),
            ("only-open", false.into()),
            ("name", "".into()),
            ("gold", 0_u32.into()),
            ("found", Value::map(found)),
        ];
        stage.change(CHOICE, Value::map(first));
    }

    fn end(&mut self, stage: &mut Stage) {
        self.close_dialogs(stage);
        self.known.forget_lists();
        (self.asked, self.refresh_at, self.typing, self.texts, self.told) = (Vec::new(), None, None, None, None);
        stage.change(DATA, Value::Nil);
        stage.change(&format!("{CHOICE}.chosen"), Value::Nil);
    }

    fn close_dialogs(&mut self, stage: &mut Stage) {
        if let Some(dialog) = self.dialog.take() {
            stage.close(dialog.window());
        }
        stage.close(PAGE);
        (self.page_of, self.is_page_open) = (None, false);
        self.known.close_page();
    }

    /// Who joins a guild, or leaves it, has other pages.
    fn follow_membership(&mut self, stage: &mut Stage) {
        let Some(own) = &self.known.own else { return };
        let is_member = own.joined.is_some();
        let tabs: &[&str] = if is_member { &MEMBER_TABS } else { &GUEST_TABS };
        let has_rule = |tab: &str| !matches!(tab, "wars" | "events") || self.known.rule(tab) == 1;
        let tabs: Vec<&str> = tabs.iter().copied().filter(|tab| has_rule(tab)).collect();
        let path = format!("{DATA}.is-member");
        if stage.value(&path) != Value::Bool(is_member) {
            if stage.value(&path) != Value::Nil {
                self.close_dialogs(stage);
                stage.change(&format!("{CHOICE}.tab"), Value::Nil);
            }
            stage.change(&path, is_member.into());
        }
        let tab = stage.text(&format!("{CHOICE}.tab"));
        if !tabs.contains(&tab.as_str()) {
            put(stage, &format!("{CHOICE}.tab"), tabs.first().copied().unwrap_or_default().into());
        }
        // What was told is about what was done in the other page.
        if matches!(self.seen.get("tab"), Some(Value::Text(before)) if *before != tab) {
            self.told = None;
        }
        let waits = |tab: &str| {
            let place = ["home", "candidates", "wars"].iter().position(|one| *one == tab);
            place.and_then(|place| self.known.notice.get(place)).is_some_and(|count| *count > 0)
        };
        let tab = |tab: &str| Value::map([("name", tab.into()), ("calls", waits(tab).into())]);
        put(stage, &format!("{DATA}.tabs"), shown::list(&tabs, |name| tab(name)));
    }

    /// The player may have closed them.
    fn follow_dialogs(&mut self, stage: &mut Stage) {
        self.dialog.take_if(|dialog| !stage.interface.is_open(dialog.window()));
        if self.is_page_open && !stage.interface.is_open(PAGE) {
            (self.page_of, self.is_page_open, self.is_stale) = (None, false, true);
            self.known.close_page();
        }
    }

    /// Does what a button asked for, once.
    fn obey(&mut self, stage: &mut Stage) -> Option<GuildRequest> {
        let path = format!("{CHOICE}.do");
        let name = stage.text(&path);
        if name.is_empty() {
            return None;
        }
        stage.change(&path, Value::Nil);
        self.is_stale = true;
        if let Some(deed) = Deed::named(&name) {
            return self.start(deed, stage);
        }
        let request = match (name.as_str(), self.dialog.as_ref()?) {
            ("answer", Dialog::Question(question)) if question.why_not(stage).is_none() => question.answered(stage),
            ("save-event", Dialog::Event(event)) => Some(forms::event_request(event.as_deref(), &self.known, stage)?),
            ("save-war", Dialog::War(offer)) => Some(forms::war_request(offer.as_deref(), stage)?),
            ("save-emblem", Dialog::Emblem { is_own }) => {
                let emblem = forms::chosen_emblem(stage).number();
                if !is_own {
                    stage.change(&format!("{CHOICE}.found.emblem"), emblem.into());
                }
                let is_new = self.known.guild().is_some_and(|guild| guild.emblem != emblem);
                (*is_own && is_new).then(|| GuildRequest::new("emblem").number(emblem))
            }
            _ => return None,
        };
        if let Some(dialog) = self.dialog.take() {
            stage.close(dialog.window());
        }
        request
    }

    fn start(&mut self, deed: Deed, stage: &mut Stage) -> Option<GuildRequest> {
        if self.why_not(deed, stage).is_some() {
            return None;
        }
        let dialog = match deeds::step(&self.known, chosen(stage), deed, stage)? {
            Step::Ask(request) => {
                match deed {
                    Deed::Invite => stage.change(&format!("{CHOICE}.name"), "".into()),
                    Deed::DepositGold | Deed::WithdrawGold => stage.change(&format!("{CHOICE}.gold"), 0_u32.into()),
                    _ => {}
                }
                return Some(request);
            }
            Step::View(guild) => {
                self.page_of = Some(guild);
                stage.change(&format!("{CHOICE}.page.page-members"), 0_u32.into());
                return None;
            }
            Step::Question(question) => {
                question.begin(stage);
                Dialog::Question(question)
            }
            Step::Emblem { is_own } => {
                let own = self.known.guild().map(|guild| guild.emblem);
                let now = if is_own { own.unwrap_or_default() } else { number(stage, "found.emblem") };
                forms::begin_emblem(now, stage);
                Dialog::Emblem { is_own }
            }
            Step::Event(event) => {
                forms::begin_event(event.as_deref(), &self.known, stage);
                Dialog::Event(event)
            }
            Step::War(offer, enemy) => {
                forms::begin_war(offer.as_deref(), &enemy, &self.known, stage);
                Dialog::War(offer)
            }
        };
        // It looks for the field to be typed in when it opens, so what it has comes before.
        let window = dialog.window();
        self.dialog = Some(dialog);
        self.show_dialog(stage);
        stage.open_window(window);
        None
    }

    fn why_not(&self, deed: Deed, stage: &Stage) -> Option<&'static str> {
        let why = self.known.why_not(deed, chosen(stage));
        let text = |name: &str| stage.text(&format!("{CHOICE}.{name}")).trim().to_owned();
        let is_same = |place: usize, name: &str| {
            let texts = self.texts.as_ref().and_then(|texts| texts.get(place));
            texts.is_some_and(|kept| *kept == text(name)).then_some("nothing-changed")
        };
        why.or_else(|| match deed {
            Deed::Found => text("found.name").is_empty().then_some("name-length"),
            Deed::SaveMotto => is_same(0, "settings.motto"),
            Deed::SaveDescription => is_same(1, "settings.description"),
            _ => None,
        })
    }

    /// Another search or order begins at the first page.
    fn follow_filter(&mut self, now: Instant, stage: &mut Stage) {
        let text = |name: &str| stage.text(&format!("{CHOICE}.{name}")).trim().to_owned();
        let given = Filter {
            search: text("search"),
            member_search: text("member-search"),
            order: text("order"),
            only_open: stage.is_true(&format!("{CHOICE}.only-open")),
        };
        if given == self.filter {
            self.typing = None;
            return;
        }
        let is_typed = given.search != self.filter.search || given.member_search != self.filter.member_search;
        let since = self.typing.take().filter(|(typed, _)| *typed == given).map_or(now, |(_, since)| since);
        if is_typed && now < since + SEARCH {
            self.typing = Some((given, since));
            return;
        }
        for name in ["guilds", "members"] {
            stage.change(&format!("{CHOICE}.page.{name}"), 0_u32.into());
        }
        self.filter = given;
    }

    /// The last page may not be there any more.
    fn follow_pages(&self, stage: &mut Stage) {
        let known = &self.known;
        let pages = [
            ("guilds", known.guilds.as_ref().map(|list| list.pages)),
            ("members", known.members.as_ref().map(|list| list.pages)),
            ("invited", known.invited.as_ref().map(|list| list.pages)),
            ("applied", known.applied.as_ref().map(|list| list.pages)),
            ("news", known.news.as_ref().map(|list| list.pages)),
            ("events", known.events.as_ref().map(|list| list.pages)),
            ("public-events", known.public_events.as_ref().map(|list| list.pages)),
            ("past-wars", known.past_wars.as_ref().map(|list| list.pages)),
            ("page-members", known.page_members.as_ref().map(|list| list.pages)),
        ];
        for (name, pages) in pages {
            let last = pages.map_or(0, |pages| pages.saturating_sub(1));
            if pages.is_some() && page(stage, name) > last {
                stage.change(&format!("{CHOICE}.page.{name}"), last.into());
            }
        }
    }

    /// What the server has to be asked for, with what is on the screen now.
    fn wanted(&self, stage: &Stage) -> Vec<GuildRequest> {
        let ask = |what: &str| GuildRequest::new(what);
        let paged = |what: &str, name: &str| ask(what).number(page(stage, name));
        let mut wanted = vec![ask("own")];
        let own = self.known.guild().map(|guild| guild.id);
        let (filter, has_events) = (&self.filter, self.known.rule("events") == 1);
        match stage.text(&format!("{CHOICE}.tab")).as_str() {
            "overview" if has_events => wanted.push(ask("events").number(0_u32)),
            "members" => wanted.extend(own.map(|own| {
                let members = ask("members").number(own).number(page(stage, "members"));
                members.text(&filter.order).text(&filter.member_search)
            })),
            "candidates" => wanted.extend([paged("invitations", "invited"), paged("applications", "applied")]),
            "bank" => wanted.push(paged("news", "news")),
            "wars" => wanted.extend(own.into_iter().flat_map(|own| {
                [ask("wars").number(own), ask("past-wars").number(own).number(page(stage, "past-wars"))]
            })),
            "events" => {
                wanted.extend(own.map(|_| paged("events", "events")));
                wanted.push(paged("public-events", "public-events"));
            }
            "search" => wanted.push(paged("list", "guilds").flag(filter.only_open).text(&filter.search)),
            _ => {}
        }
        if let Some(guild) = self.page_of {
            let members = ask("members").number(guild).number(page(stage, "page-members"));
            // The list behind it is of the same guild when it is the own one, and is asked for again after it.
            wanted.retain(|request| own != Some(guild) || !request.as_str().starts_with("members\t"));
            wanted.extend([ask("page").number(guild), members.text("rank").text(""), ask("wars").number(guild)]);
        }
        wanted
    }

    /// What the player changes in the texts stays, even when something else of the guild changes.
    fn show_texts(&mut self, stage: &mut Stage) {
        let Some(joined) = self.known.joined() else { return };
        let now = [joined.motto.clone(), joined.page.description.clone()];
        let mut counts = Vec::new();
        for (place, name) in ["motto", "description"].into_iter().enumerate() {
            let path = format!("{CHOICE}.settings.{name}");
            let before = self.texts.as_ref().and_then(|texts| texts.get(place));
            if before.is_none_or(|before| *before == stage.text(&path).trim()) {
                put(stage, &path, now.get(place).cloned().unwrap_or_default().into());
            }
            counts.push((name, (stage.text(&path).chars().count() as u32).into()));
        }
        put(stage, &format!("{DATA}.counts"), Value::map(counts));
        self.texts = Some(now);
    }

    fn show(&mut self, stage: &mut Stage) {
        self.show_texts(stage);
        let known = &self.known;
        let ranks = known.joined().map(|joined| joined.ranks.iter().enumerate().map(shown::rank).collect());
        let own = known.own.as_ref();
        let sent = |all: Option<&Vec<_>>| shown::whole(all.map_or(&[], Vec::as_slice), shown::invitation);
        let rules = known.rules.iter().map(|(name, rule)| (name.as_str(), Value::Number(*rule as f64)));
        let chosen = chosen(stage);
        let why = Deed::ALL.map(|(deed, name)| (name, forms::key("why", self.why_not(deed, stage))));
        let needs = known.needs().into_iter().filter(|(_, needed, _)| *needed > 0).map(|(name, needed, is_met)| {
            Value::map([("name", name.into()), ("needed", Value::Number(needed as f64)), ("is-met", is_met.into())])
        });
        let found = Value::map([
            ("needs", Value::List(needs.collect())),
            ("emblem", shown::emblem(number(stage, "found.emblem"))),
        ]);
        let gold = own.map_or(0, |own| own.gold);
        let application = chosen.applied(known).map_or("", |one| &one.message);
        let parts = [
            ("rules", Value::map(rules)),
            ("gold", Value::Number(gold as f64)),
            ("invitations", sent(own.map(|own| &own.invitations))),
            ("applications", sent(own.map(|own| &own.applications))),
            ("own", shown::own(known, chosen)),
            ("found", found),
            ("ranks", ranks.map_or(Value::Nil, Value::List)),
            ("guilds", shown::paged(known.guilds.as_ref(), shown::guild)),
            // The server sorts each column in one direction only.
            ("order", Value::map([(self.filter.order.as_str(), "down".into())])),
            ("members", shown::paged(known.members.as_ref(), |one| shown::member(one, known))),
            ("invited", shown::paged(known.invited.as_ref(), shown::candidate)),
            ("applied", shown::paged(known.applied.as_ref(), shown::candidate)),
            ("application", application.into()),
            ("news", shown::paged(known.news.as_ref(), shown::news)),
            ("events", shown::paged(known.events.as_ref(), |one| shown::event(one, known))),
            ("public-events", shown::paged(known.public_events.as_ref(), |one| shown::event(one, known))),
            ("chosen-event", chosen.event(known).map_or(Value::Nil, |one| shown::event(one, known))),
            ("wars", shown::whole(&known.wars, shown::war)),
            ("offers", shown::whole(&known.offers, shown::offer)),
            ("past-wars", shown::paged(known.past_wars.as_ref(), shown::past_war)),
            ("page", known.page.as_ref().map_or(Value::Nil, shown::page)),
            ("page-members", shown::paged(known.page_members.as_ref(), |one| shown::member(one, known))),
            ("page-wars", shown::whole(&known.page_wars, shown::war)),
            ("why", Value::map(why)),
        ];
        for (name, value) in parts {
            put(stage, &format!("{DATA}.{name}"), value);
        }
        if known.page.is_some() && !self.is_page_open {
            stage.open_window(PAGE);
            self.is_page_open = true;
        }
        self.show_dialog(stage);
        self.show_told(stage);
    }

    fn show_dialog(&self, stage: &mut Stage) {
        match &self.dialog {
            Some(Dialog::Question(question)) => {
                let why = forms::key("why", question.why_not(stage));
                put(stage, &format!("{DATA}.question"), question.shown());
                put(stage, &format!("{DATA}.why.answer"), why);
            }
            Some(Dialog::Emblem { .. }) => forms::show_emblem(stage),
            Some(Dialog::Event(event)) => forms::show_event(event.as_deref(), &self.known, stage),
            Some(Dialog::War(offer)) => forms::show_war(offer.as_deref(), stage),
            None => {}
        }
    }

    /// A reason that this client does not know is told as one that passes, and what has no text is seen by itself.
    fn show_told(&self, stage: &mut Stage) {
        let told = self.told.as_ref().and_then(|(key, is_good, _)| {
            let is_known = stage.interface.translate(key, &[]) != *key;
            let key = if is_known { Some(key.as_str()) } else { (!is_good).then_some("guild.why.later") };
            Some(Value::map([("text", key?.into()), ("is-good", (*is_good).into())]))
        });
        put(stage, &format!("{DATA}.told"), told.unwrap_or_default());
        if self.told.as_ref().is_some_and(|(key, ..)| key == "guild.done.found") {
            for name in ["name", "motto", "description"] {
                put(stage, &format!("{CHOICE}.found.{name}"), "".into());
            }
        }
    }
}

/// Changes what is shown only when it is another, so that the windows do not look at it again.
fn put(stage: &mut Stage, path: &str, value: Value) {
    if stage.value(path) != value {
        stage.change(path, value);
    }
}

/// A number that the player chose or typed.
fn number(stage: &Stage, name: &str) -> u32 {
    stage.number(&format!("{CHOICE}.{name}")).unwrap_or_default().max(0.0) as u32
}

fn page(stage: &Stage, name: &str) -> u32 {
    number(stage, &format!("page.{name}"))
}

fn chosen(stage: &Stage) -> Chosen {
    let of = |name: &str| number(stage, &format!("chosen.{name}"));
    Chosen {
        invitation: of("invitation"),
        application: of("application"),
        guild: of("guild"),
        member: of("member"),
        invited: of("invited"),
        applied: of("applied"),
        rank: of("rank"),
        war: of("war"),
        event: of("event"),
        gold: stage.number(&format!("{CHOICE}.gold")).unwrap_or_default().max(0.0) as u64,
    }
}

#[cfg(test)]
mod tests;
