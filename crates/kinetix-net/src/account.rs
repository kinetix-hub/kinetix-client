// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The login: the site checks the password and gives a session, which is all the server of the game sees.

use std::io;
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use thiserror::Error;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

const MOST_PLACES: u32 = 4;
const ANSWERING: Duration = Duration::from_secs(20);
/// Far more than an account with many characters needs.
const MOST_BYTES: u64 = 1024 * 1024;
/// The code of the site for "one more step is needed".
const NEEDS_CODE: i64 = 6;

/// What the player typed. It cannot be printed, so that it never ends in a log.
#[derive(Clone)]
pub struct Credentials {
    pub email: String,
    pub password: String,
    pub code: Option<(CodeKind, String)>,
}

/// Where the player finds the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeKind {
    /// In the program of the phone.
    App,
    Email,
    /// Also in the email, because the computer is new.
    Device,
}

pub enum Answer {
    Entered(Account),
    NeedsCode { kind: CodeKind, text: String },
    Refused(String),
}

/// An account that is in. The session cannot be printed either.
pub struct Account {
    pub session: String,
    pub is_premium: bool,
    /// Seconds since 1970.
    pub premium_until: i64,
    pub characters: Vec<Character>,
    pub worlds: Vec<World>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Character {
    pub name: String,
    #[serde(rename = "worldid")]
    pub world: i64,
    pub level: u32,
    pub vocation: String,
    #[serde(rename = "ishidden")]
    pub is_hidden: bool,
    #[serde(rename = "ismaincharacter")]
    pub is_main: bool,
    /// ASSUMED(15.40): as our site says, 0 when the reward of the day was taken and 1 when it waits.
    #[serde(rename = "dailyrewardstate")]
    pub reward: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct World {
    pub id: i64,
    pub name: String,
    #[serde(rename = "externaladdressprotected")]
    pub host: String,
    #[serde(rename = "externalportprotected")]
    pub port: u16,
    #[serde(rename = "pvptype")]
    pub rules: i64,
}

#[derive(Debug, Error)]
pub enum SiteError {
    #[error("the address of the site is not valid")]
    BadAddress,
    /// The password would be seen by anyone on the way.
    #[error("the site must use https")]
    Unprotected,
    #[error("the site does not answer: {0}")]
    Unreachable(String),
    #[error("the site had a problem (HTTP {0})")]
    Status(u16),
    #[error("the answer of the site was not understood")]
    BadAnswer,
}

/// A question to the site. Dropping it forgets the answer.
pub struct Login {
    answer: Receiver<Result<Answer, SiteError>>,
}

impl Login {
    /// Returns at once. `wake` is called, from another thread, when there is an answer.
    pub fn start(address: String, credentials: Credentials, wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        let (send, answer) = sync_channel(1);
        thread::Builder::new().name("site".into()).spawn(move || {
            let asked = ask(&address, &credentials);
            drop(credentials);
            // It only fails when the player gave up.
            if send.send(asked).is_ok() {
                wake();
            }
        })?;
        Ok(Self { answer })
    }

    /// The answer, once.
    pub fn next(&self) -> Option<Result<Answer, SiteError>> {
        self.answer.try_recv().ok()
    }
}

/// Only this computer can be asked without protection, which is how a site is tried before it is published.
pub(crate) fn check(address: &str) -> Result<(), SiteError> {
    let address: ureq::http::Uri = address.parse().map_err(|_| SiteError::BadAddress)?;
    match (address.scheme_str(), address.host()) {
        (Some("https"), Some(_)) | (Some("http"), Some("localhost" | "127.0.0.1" | "[::1]")) => Ok(()),
        (Some("http"), Some(_)) => Err(SiteError::Unprotected),
        _ => Err(SiteError::BadAddress),
    }
}

/// Who asks. It only goes to the address that it is given, and to no other.
pub(crate) fn agent(answering: Duration) -> ureq::Agent {
    configured(answering, 0, false)
}

/// Who asks for a file that may be kept in another place, as the ones of GitHub are. What comes has to be checked.
pub(crate) fn following(address: &str, answering: Duration) -> ureq::Agent {
    configured(answering, MOST_PLACES, address.starts_with("https"))
}

fn configured(answering: Duration, places: u32, is_protected: bool) -> ureq::Agent {
    // The certificates are the ones of the system.
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .timeout_global(Some(answering))
        .max_redirects(places)
        .https_only(is_protected)
        .http_status_as_error(false)
        .user_agent("kinetix-client")
        .tls_config(tls)
        .build()
        .into()
}

/// What the site answers to a question.
pub(crate) fn post(agent: &ureq::Agent, address: &str, question: &serde_json::Value) -> Result<Vec<u8>, SiteError> {
    let unreachable = |error: ureq::Error| SiteError::Unreachable(error.to_string());
    let mut answer = agent
        .post(address)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .send(question.to_string())
        .map_err(unreachable)?;
    if !answer.status().is_success() {
        return Err(SiteError::Status(answer.status().as_u16()));
    }
    answer.body_mut().with_config().limit(MOST_BYTES).read_to_vec().map_err(unreachable)
}

fn ask(address: &str, credentials: &Credentials) -> Result<Answer, SiteError> {
    check(address)?;
    let mut question = serde_json::json!({
        "type": "login",
        "email": credentials.email,
        "password": credentials.password,
        "clienttype": "Kinetix",
        "clientversion": env!("CARGO_PKG_VERSION"),
        "operatingsystem": std::env::consts::OS,
    });
    if let Some((kind, code)) = &credentials.code {
        let name = match kind {
            CodeKind::App => "token",
            CodeKind::Email => "emailcode",
            CodeKind::Device => "deviceverificationcode",
        };
        if let Some(question) = question.as_object_mut() {
            question.insert(name.into(), code.as_str().into());
        }
    }
    read(&post(&agent(ANSWERING), address, &question)?)
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Written {
    #[serde(rename = "errorCode")]
    error: Option<i64>,
    #[serde(rename = "errorMessage")]
    text: String,
    #[serde(rename = "deviceverification")]
    is_device: bool,
    #[serde(rename = "haspendingcode")]
    pending: Option<bool>,
    #[serde(rename = "loginconfirmationtoken")]
    confirmation: Option<String>,
    session: Option<WrittenSession>,
    playdata: Option<PlayData>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct WrittenSession {
    sessionkey: String,
    ispremium: bool,
    premiumuntil: i64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PlayData {
    characters: Vec<Character>,
    worlds: Vec<World>,
}

fn read(body: &[u8]) -> Result<Answer, SiteError> {
    let written: Written = serde_json::from_slice(body).map_err(|_| SiteError::BadAnswer)?;
    if let Some(error) = written.error {
        // An account that nobody used for a year is confirmed in the site.
        if error != NEEDS_CODE || written.confirmation.is_some() {
            return Ok(Answer::Refused(written.text));
        }
        let kind = match (written.is_device, written.pending) {
            (true, _) => CodeKind::Device,
            (false, Some(_)) => CodeKind::Email,
            (false, None) => CodeKind::App,
        };
        return Ok(Answer::NeedsCode { kind, text: written.text });
    }
    let (Some(session), Some(play)) = (written.session, written.playdata) else {
        return Err(SiteError::BadAnswer);
    };
    if session.sessionkey.is_empty() {
        return Err(SiteError::BadAnswer);
    }
    Ok(Answer::Entered(Account {
        session: session.sessionkey,
        is_premium: session.ispremium,
        premium_until: session.premiumuntil,
        characters: play.characters,
        worlds: play.worlds,
    }))
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;

    use super::*;

    fn credentials(code: Option<(CodeKind, String)>) -> Credentials {
        Credentials { email: "ana@example.com".into(), password: "a \"b\" ç".into(), code }
    }

    /// A site that gives one answer, and returns what it was asked.
    fn site(answer: &'static str, code: Option<(CodeKind, String)>) -> (Result<Answer, SiteError>, serde_json::Value) {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/api/login", door.local_addr().unwrap());
        let asked = thread::spawn(move || {
            let (mut stream, _) = door.accept().unwrap();
            let mut heard = Vec::new();
            loop {
                let mut part = [0; 1024];
                let count = stream.read(&mut part).unwrap();
                heard.extend_from_slice(&part[..count]);
                let text = String::from_utf8_lossy(&heard).into_owned();
                if let Some((_, body)) = text.split_once("\r\n\r\n")
                    && let Ok(body) = serde_json::from_str(body)
                {
                    stream.write_all(answer.as_bytes()).unwrap();
                    return body;
                }
            }
        });
        (ask(&address, &credentials(code)), asked.join().unwrap())
    }

    #[test]
    fn asks_the_site_and_reads_the_account() {
        let answer = concat!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n",
            r#"{"playdata":{"characters":[{"worldid":3,"name":"Ana","level":8,"new":1}],"worlds":[{"id":3,"name":"Kin","#,
            r#""externaladdressprotected":"127.0.0.1","externalportprotected":7172}]},"session":{"sessionkey":"abc"}}"#
        );
        let (answer, asked) = site(answer, Some((CodeKind::Email, "123".into())));
        let Answer::Entered(account) = answer.unwrap() else { panic!("not in") };
        assert_eq!((account.session.as_str(), account.characters[0].level), ("abc", 8));
        assert_eq!((account.worlds[0].port, account.characters[0].world), (7172, 3));
        assert_eq!((&asked["password"], &asked["emailcode"]), (&"a \"b\" ç".into(), &"123".into()));
    }

    #[test]
    fn the_password_is_not_sent_to_another_place() {
        let moved = "HTTP/1.1 307 Moved\r\nLocation: http://127.0.0.1:9/\r\nContent-Length: 0\r\n\r\n";
        assert!(matches!(site(moved, None).0, Err(SiteError::Status(307) | SiteError::Unreachable(_))));
        for (address, protected) in [
            ("https://example.com/login", true),
            ("http://localhost:8000/api/login", true),
            ("http://example.com/login", false),
            ("http://127.0.0.1.example.com/login", false),
            ("ftp://example.com", false),
            ("example.com/login", false),
            ("", false),
        ] {
            assert_eq!(check(address).is_ok(), protected, "{address}");
        }
    }

    #[test]
    fn what_the_site_refuses_is_told_apart() {
        let kind = |body: &str| match read(body.as_bytes()) {
            Ok(Answer::NeedsCode { kind, .. }) => Some(kind),
            Ok(Answer::Refused(text)) => {
                assert_eq!(text, "No.");
                None
            }
            _ => panic!("{body}"),
        };
        assert_eq!(kind(r#"{"errorCode":3,"errorMessage":"No."}"#), None);
        assert_eq!(kind(r#"{"errorCode":6}"#), Some(CodeKind::App));
        assert_eq!(kind(r#"{"errorCode":6,"haspendingcode":true}"#), Some(CodeKind::Email));
        assert_eq!(kind(r#"{"errorCode":6,"haspendingcode":true,"deviceverification":true}"#), Some(CodeKind::Device));
        assert_eq!(kind(r#"{"errorCode":6,"errorMessage":"No.","loginconfirmationtoken":"x"}"#), None);
    }

    #[test]
    fn a_bad_answer_is_only_an_error() {
        for body in [
            "",
            "<html>",
            "[]",
            "{}",
            r#"{"session":{"sessionkey":""},"playdata":{}}"#,
            r#"{"session":{"sessionkey":"a"},"playdata":{"characters":[{"level":-1}]}}"#,
            r#"{"session":{"sessionkey":"a"},"playdata":{"worlds":[{"externalportprotected":99999}]}}"#,
        ] {
            assert!(matches!(read(body.as_bytes()), Err(SiteError::BadAnswer)), "{body}");
        }
    }
}
