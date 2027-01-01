// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The windows of the guilds, with the real files and without a window of the system.

use kinetix_protocol::{
    Candidate, Guild, GuildInvitation, GuildList, GuildPage, GuildRank, Joined, Member, OwnGuild, RankLevel,
};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    guilds: Guilds,
    now: Instant,
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        let mut client = Self { stage, guilds: Guilds::default(), now: Instant::now() };
        client.guilds.close(&mut client.stage);
        client
    }

    /// Returns what is asked, as it is written for the server, with `|` between its parts.
    fn step(&mut self) -> Vec<String> {
        self.stage.update();
        let orders = self.guilds.update(self.now, &mut self.stage);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        let written = |order| match order {
            Order::AskGuild(request) => request.as_str().replace('\t', "|"),
            other => panic!("{other:?}"),
        };
        orders.into_iter().map(written).collect()
    }

    fn click(&mut self, selector: &str) -> Vec<String> {
        self.stage.click(selector).unwrap_or_else(|| panic!("nothing matches '{selector}'"));
        self.step()
    }

    fn act(&mut self, deed: &str) -> Vec<String> {
        self.choose("do", deed.into());
        self.step()
    }

    fn hear(&mut self, answer: GuildAnswer) -> Vec<String> {
        self.guilds.hear(&Message::Guild(Box::new(answer)), self.now);
        self.step()
    }

    fn wait(&mut self, time: Duration) -> Vec<String> {
        self.now += time;
        self.step()
    }

    fn choose(&mut self, name: &str, value: Value) {
        self.stage.change(&format!("{CHOICE}.{name}"), value);
    }

    fn tab(&mut self, name: &str) -> Vec<String> {
        self.click(&format!("#guild .picture.{name}"))
    }

    fn with_rules() -> Self {
        let mut client = Self::new();
        let rules = [
            ("enabled", 1),
            ("applications", 1),
            ("wars", 1),
            ("level", 8),
            ("cost", 100),
            ("vice-leaders", 4),
            ("events", 1),
            ("maximum-events", 10),
            ("event-days", 60),
            ("minimum-days", 7),
            ("maximum-days", 180),
            ("minimum-kills", 10),
            ("maximum-kills", 1000),
            ("maximum-fee", 5000),
            ("promotion", 1),
        ];
        assert!(client.hear(GuildAnswer::Rules(rules.map(|(name, rule)| (name.to_owned(), rule)).into())).is_empty());
        client
    }

    /// The window is open, for a character without a guild.
    fn as_guest() -> Self {
        let mut client = Self::with_rules();
        client.stage.open_window(WINDOW);
        assert_eq!(client.step(), ["open", "own"]);
        client.hear(GuildAnswer::Own(Box::new(own(None))));
        client
    }

    /// The window is open, for a character with this rank.
    fn as_member(level: RankLevel) -> Self {
        let mut client = Self::with_rules();
        client.stage.open_window(WINDOW);
        client.step();
        client.hear(GuildAnswer::Own(Box::new(own(Some(joined(level))))));
        client
    }

    fn with_members(level: RankLevel) -> Self {
        let mut client = Self::as_member(level);
        assert_eq!(client.tab("members"), ["members|7|0|rank|"]);
        let members = [(1, "Ana", 1), (2, "Bob", 2), (3, "Eva", 3)].map(|(id, name, rank)| member(id, name, rank));
        client.hear(GuildAnswer::Members { guild: 7, list: page_of(members.into(), 0, 3) });
        client
    }
}

const NOW: u64 = 1_800_000_000;

fn own(joined: Option<Joined>) -> OwnGuild {
    let id = joined.as_ref().map_or(9, |joined| joined.rank);
    OwnGuild { now: NOW, id, name: "Ana".into(), is_premium: true, level: 50, gold: 900, joined, ..OwnGuild::default() }
}

fn guild(id: u32, name: &str) -> Guild {
    Guild {
        id,
        name: name.into(),
        emblem: 0x0102_0300,
        is_active: true,
        takes_applications: true,
        members: 3,
        ..Guild::default()
    }
}

/// The identifier of each rank is its place, from 1, and the one of who has it.
fn joined(level: RankLevel) -> Joined {
    let rank = |id, name: &str, level| GuildRank { id, name: name.into(), level, members: 1, ..GuildRank::default() };
    let page = GuildPage { guild: guild(7, "Lions"), leader: "Ana".into(), ..GuildPage::default() };
    Joined {
        page,
        motto: "Welcome".into(),
        gold: 500,
        level,
        rank: match level {
            RankLevel::Leader => 1,
            RankLevel::ViceLeader => 2,
            RankLevel::Member => 3,
        },
        ranks: vec![
            rank(1, "Leader", RankLevel::Leader),
            rank(2, "Vice", RankLevel::ViceLeader),
            rank(3, "Member", RankLevel::Member),
            GuildRank { members: 0, ..rank(4, "Recruit", RankLevel::Member) },
        ],
        ..Joined::default()
    }
}

fn candidate(id: u32, name: &str) -> Candidate {
    Candidate { id, name: name.into(), level: 20, message: format!("I am {name}"), ..Candidate::default() }
}

fn member(id: u32, name: &str, rank: u32) -> Member {
    let level = match rank {
        1 => RankLevel::Leader,
        2 => RankLevel::ViceLeader,
        _ => RankLevel::Member,
    };
    Member { who: candidate(id, name), rank, level, ..Member::default() }
}

fn page_of<T>(entries: Vec<T>, page: u32, pages: u32) -> GuildList<T> {
    GuildList { page, pages, total: entries.len() as u32, entries }
}

fn problem(asked: &str, why: &str) -> GuildAnswer {
    GuildAnswer::Problem { asked: asked.into(), why: why.into() }
}

#[test]
fn a_server_without_guilds_has_no_window_for_them() {
    let mut client = Client::new();
    client.stage.open_window(WINDOW);
    assert!(client.step().is_empty());
    assert!(!client.stage.interface.is_open(WINDOW) && !client.stage.is_true("guild.is-on"));

    let mut client = Client::as_guest();
    assert!(client.stage.is_true("guild.is-on"));
    assert_eq!(client.hear(GuildAnswer::Rules([("enabled".to_owned(), 0)].into())), ["close"]);
    assert!(!client.stage.interface.is_open(WINDOW), "the guilds were turned off while it was open");
}

#[test]
fn the_button_calls_only_while_the_window_is_closed() {
    let mut client = Client::with_rules();
    client.hear(GuildAnswer::Notice([0, 0, 1]));
    assert!(client.stage.is_true("guild.calls"));
    client.stage.open_window(WINDOW);
    client.step();
    assert!(!client.stage.is_true("guild.calls"));
}

#[test]
fn a_guest_joins_the_guild_that_invited_it() {
    let mut client = Client::as_guest();
    let invitation = GuildInvitation { guild: 7, name: "Lions".into(), at: NOW, ..GuildInvitation::default() };
    client.hear(GuildAnswer::Own(Box::new(OwnGuild { invitations: vec![invitation], ..own(None) })));
    assert_eq!(client.stage.text("guild.why.join"), "guild.why.choose-guild");
    assert!(client.act("join").is_empty(), "nothing is chosen");
    client.click("#guild .invitations table-row");
    client.click("#guild guild-act");
    assert!(client.stage.interface.is_open("guild-question"));
    assert_eq!(client.click("#guild-question #ok"), ["join|7"]);
    assert!(!client.stage.interface.is_open("guild-question"));

    client.hear(GuildAnswer::Done("join".into()));
    assert_eq!(client.stage.text("guild.told.text"), "guild.done.join");
    assert_eq!(client.wait(REFRESH), ["own"]);
    client.hear(GuildAnswer::Own(Box::new(own(Some(joined(RankLevel::Member))))));
    assert_eq!(client.stage.text("guild-choice.tab"), "overview", "the pages are others now");
    client.wait(TOLD);
    assert_eq!(client.stage.value("guild.told"), Value::Nil);
}

#[test]
fn a_guild_is_founded_with_its_emblem() {
    let mut client = Client::as_guest();
    client.tab("found");
    assert_eq!(client.stage.text("guild.why.found"), "guild.why.name-length");
    assert_ne!(client.stage.value("guild.found.emblem"), Value::Nil, "there is one from the beginning");
    client.choose("found.name", "Lions".into());
    client.choose("found.motto", "Hi\tall".into());
    client.act("choose-emblem");
    client.click("#guild-emblem .choice");
    client.choose("emblem.symbol", 5.into());
    assert!(client.click("#guild-emblem #ok").is_empty());
    let emblem = client.stage.number("guild-choice.found.emblem").unwrap() as u32;
    assert_eq!((emblem >> 24, emblem & 0xFF), (1, 5));
    client.act("found");
    assert_eq!(client.stage.text("guild.question.about"), "found-for-gold");
    assert_eq!(client.click("#guild-question #ok"), [format!("found|Lions|Hi\\tall||{emblem}")]);
    client.hear(problem("found", "name-taken"));
    assert_eq!(client.stage.text("guild.told.text"), "guild.why.name-taken");
    assert_eq!(client.stage.text("guild-choice.found.name"), "Lions", "to be written in another way");
    client.hear(GuildAnswer::Done("found".into()));
    assert_eq!(client.stage.text("guild-choice.found.name"), "");
}

#[test]
fn the_members_are_sorted_searched_and_turned() {
    let mut client = Client::with_members(RankLevel::Leader);
    assert_eq!(client.click("#guild pager .icon.more"), ["members|7|1|rank|"]);
    client.choose("order", "level".into());
    assert_eq!(client.step(), ["members|7|0|level|"], "another order begins at the first page");
    client.choose("member-search", "ev".into());
    assert!(client.step().is_empty(), "who types is not done yet");
    client.choose("member-search", "eva".into());
    assert!(client.wait(SEARCH / 2).is_empty());
    assert_eq!(client.wait(SEARCH), ["members|7|0|level|eva"]);

    client.choose("page.members", 9.into());
    client.step();
    client.hear(GuildAnswer::Members { guild: 7, list: page_of(Vec::new(), 1, 2) });
    assert_eq!(client.stage.number("guild-choice.page.members"), Some(1.0), "the last one that there is");
}

#[test]
fn what_is_not_allowed_says_why() {
    let mut client = Client::with_members(RankLevel::ViceLeader);
    client.choose("chosen.member", 1.into());
    client.step();
    assert_eq!(client.stage.text("guild.why.exclude"), "guild.why.not-below");
    assert_eq!(client.stage.text("guild.why.give-title"), "guild.why.only-leader");
    assert!(client.act("exclude").is_empty() && !client.stage.interface.is_open("guild-question"));
    client.choose("chosen.member", 3.into());
    client.act("exclude");
    assert_eq!(client.click("#guild-question #ok"), ["exclude|3"]);
}

#[test]
fn a_member_gets_another_rank() {
    let mut client = Client::with_members(RankLevel::Leader);
    client.choose("chosen.member", 3.into());
    client.act("give-rank");
    assert!(client.click("#guild-question #ok").is_empty(), "it has this rank already");
    client.act("give-rank");
    client.click("#guild-question .row");
    assert_eq!(client.click("#guild-question #ok"), ["give-rank|3|2"]);
    client.act("give-rank");
    client.click("#guild-question #cancel");
    assert!(!client.stage.interface.is_open("guild-question"));
    assert!(client.act("answer").is_empty(), "nothing is asked any more");
}

#[test]
fn a_guild_is_disbanded_only_with_its_name() {
    let mut client = Client::as_member(RankLevel::Leader);
    client.act("disband");
    assert!(client.click("#guild-question #ok").is_empty());
    client.choose("answer.text", "Lions".into());
    client.step();
    assert_eq!(client.click("#guild-question #ok"), ["disband|Lions"]);
}

#[test]
fn ranks_move_only_among_their_own_kind() {
    let mut client = Client::as_member(RankLevel::Leader);
    client.tab("ranks");
    client.choose("chosen.rank", 3.into());
    client.step();
    assert_eq!(client.stage.text("guild.why.rank-up"), "guild.why.rank-order");
    assert_eq!(client.stage.text("guild.why.remove-rank"), "guild.why.rank-in-use");
    assert_eq!(client.act("rank-down"), ["move-rank|3|3"]);
    client.act("goal");
    client.choose("answer.goal", "level".into());
    client.choose("answer.amount", 80.into());
    client.step();
    assert_eq!(client.click("#guild-question #ok"), ["rank-goal|3|2|80"]);
}

#[test]
fn gold_is_moved_only_when_there_is_enough() {
    let mut client = Client::as_member(RankLevel::Leader);
    assert_eq!(client.tab("bank"), ["news|0"]);
    assert_eq!(client.stage.text("guild.why.deposit"), "guild.why.no-amount");
    client.choose("gold", 600.into());
    client.step();
    assert_eq!(client.stage.text("guild.why.withdraw"), "guild.why.gold");
    assert_eq!(client.act("deposit"), ["deposit|600"]);
    assert_eq!(client.stage.number("guild-choice.gold"), Some(0.0));
}

#[test]
fn a_war_is_declared_and_an_event_is_announced() {
    let mut client = Client::as_member(RankLevel::Leader);
    assert_eq!(client.tab("wars"), ["wars|7", "past-wars|7|0"]);
    client.act("declare-war");
    assert_eq!(client.stage.text("guild.war.why"), "guild.why.no-enemy");
    client.choose("war.enemy", "Night Watch".into());
    client.choose("war.fee", 300.into());
    client.step();
    assert_eq!(client.click("#guild-war #ok"), ["declare-war|Night Watch|30|100|300|0|"]);

    assert_eq!(client.tab("events"), ["events|0", "public-events|0"]);
    client.act("announce");
    assert_eq!(client.stage.text("guild.event.why"), "guild.why.event-title");
    client.choose("event.title", "Hunt".into());
    client.choose("event.day", 31.into());
    client.choose("event.month", 2.into());
    client.step();
    assert_eq!(client.stage.text("guild.event.why"), "guild.why.no-such-day");
    assert!(client.act("save-event").is_empty());
    client.click("#guild-event #cancel");
    client.act("announce");
    client.choose("event.title", "Hunt".into());
    let [asked] = &client.act("save-event")[..] else { panic!("one request") };
    assert!(asked.starts_with("announce|1800") && asked.ends_with("|0|Hunt|"), "{asked}");
}

#[test]
fn the_texts_that_are_being_written_stay() {
    let mut client = Client::as_member(RankLevel::Leader);
    client.tab("settings");
    assert_eq!(client.stage.text("guild-choice.settings.motto"), "Welcome");
    assert_eq!(client.stage.text("guild.why.save-motto"), "guild.why.nothing-changed");
    client.choose("settings.motto", "Welcome all".into());
    client.step();
    let mut other = joined(RankLevel::Leader);
    other.page.description = "We hunt".into();
    client.hear(GuildAnswer::Own(Box::new(own(Some(other)))));
    assert_eq!(client.stage.text("guild-choice.settings.motto"), "Welcome all");
    assert_eq!(client.stage.text("guild-choice.settings.description"), "We hunt");
    assert_eq!(client.act("save-motto"), ["motto|Welcome all"]);
    assert_eq!(client.act("take-applications"), ["take-applications|0"]);
}

#[test]
fn another_guild_is_looked_at_in_its_own_window() {
    let mut client = Client::as_guest();
    assert!(client.tab("search").is_empty() || client.guilds.asked.len() == 2);
    client.hear(GuildAnswer::Guilds(page_of(vec![guild(7, "Lions")], 0, 1)));
    client.click("#guild .guilds table-row");
    assert_eq!(client.act("view-guild"), ["page|7", "members|7|0|rank|", "wars|7"]);
    let page = GuildPage { guild: guild(7, "Lions"), leader: "Ana".into(), ..GuildPage::default() };
    client.hear(GuildAnswer::Page(Box::new(page)));
    client.hear(GuildAnswer::Members { guild: 7, list: page_of(vec![member(1, "Ana", 1)], 0, 1) });
    assert!(client.stage.interface.is_open(PAGE));
    client.act("apply-to-page");
    client.step();
    assert!(client.stage.interface.is_typing(), "the text can be written at once");
    client.choose("answer.text", "Hello".into());
    assert_eq!(client.click("#guild-question #ok"), ["apply|7|Hello"]);
    client.click("#guild-page #close");
    assert!(client.guilds.page_of.is_none() && client.guilds.known.page.is_none());
}

#[test]
fn what_was_refused_for_being_too_fast_is_asked_again() {
    let mut client = Client::as_member(RankLevel::Member);
    client.tab("bank");
    client.hear(problem("news", "busy"));
    assert_eq!(client.stage.value("guild.told"), Value::Nil);
    assert!(client.wait(RETRY / 2).is_empty());
    assert_eq!(client.wait(RETRY), ["own", "news|0"]);
    client.hear(problem("leave", "something-new"));
    assert_eq!(client.stage.text("guild.told.text"), "guild.why.later", "a reason that is not known here");
}

#[test]
fn only_changes_of_what_is_seen_are_asked_for() {
    let mut client = Client::as_member(RankLevel::Member);
    client.hear(GuildAnswer::Changed { about_own: false, guilds: vec![8] });
    assert!(client.wait(REFRESH).is_empty());
    client.hear(GuildAnswer::Changed { about_own: false, guilds: vec![7] });
    assert_eq!(client.wait(REFRESH), ["own", "events|0"]);
}

#[test]
fn closing_forgets_the_lists_and_leaving_forgets_everything() {
    let mut client = Client::with_members(RankLevel::Leader);
    client.click("#guild #close");
    assert!(client.guilds.known.members.is_none() && client.guilds.known.own.is_some());
    assert!(client.guilds.asked.is_empty() && client.stage.is_true("guild.is-on"));
    client.guilds.close(&mut client.stage);
    assert!(client.guilds.known.own.is_none());
    assert_eq!((client.stage.value(DATA), client.stage.value(CHOICE)), (Value::Nil, Value::Nil));
}

#[test]
fn every_reason_and_every_button_has_a_text() {
    let client = Client::new();
    let has = |key: String| client.stage.interface.translate(&key, &[]) != key;
    let silent = [Deed::ApplyToPage, Deed::TakeApplications];
    for (_, name) in Deed::ALL.into_iter().filter(|(deed, _)| !silent.contains(deed)) {
        assert!(has(format!("guild.do.{name}")), "{name}");
    }
    let sources = [include_str!("rights.rs"), include_str!("forms.rs"), include_str!("deeds.rs")];
    let whys = sources.iter().flat_map(|source| source.split(['"', '\n'])).filter(|word| word.contains('-'));
    let words = whys.filter(|word| word.chars().all(|letter| letter.is_ascii_lowercase() || letter == '-'));
    let places = ["why", "do", "questions", "until"];
    let others = [
        "vice-leaders",
        "war-cost",
        "event-days",
        "enemy-fee",
        "is-public",
        "is-change",
        "is-answer",
        "maximum-events",
        "apply-to-page",
        "take-applications",
        "move-rank",
        "rank-goal",
        "hold-member",
    ];
    for word in words.filter(|word| !others.contains(word)) {
        assert!(places.iter().any(|place| has(format!("guild.{place}.{word}"))), "{word}");
    }
}
