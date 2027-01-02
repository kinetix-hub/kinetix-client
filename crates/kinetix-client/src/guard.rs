// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What players install opens twice: the first one only keeps what the second one writes, and sees how it ends. So even
//! a fault in the driver of the graphics card, which no program survives, leaves something to read.

use std::fs::{self, File, OpenOptions};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};

use crate::arguments::Arguments;
use crate::crash::{self, Report};
use crate::settings::{Kept, read};

const MOST_LOGS: usize = 10;
/// A mistake that repeats at each frame would fill the disk.
const LARGEST_LOG: u64 = 4 * 1024 * 1024;
const LOOK: Duration = Duration::from_secs(30);
/// The end of the log goes with the report.
const TOLD: usize = 32 * 1024;
/// More than this does not fit in a message of the system.
const LONGEST_REASON: usize = 600;

/// How the client ended.
#[derive(Debug, PartialEq, Eq)]
enum Ending {
    /// The player closed it, or the system did.
    Closed,
    /// It said why it could not go on.
    Failed,
    Crashed(String),
}

pub fn is_needed(arguments: &Arguments) -> bool {
    cfg!(feature = "packaged") && arguments.logs_in() && !arguments.watched
}

/// Opens the client and waits for its end. `None` when nothing can be written, and so nothing was opened.
pub fn run(arguments: &Arguments) -> Option<Result<()>> {
    let kept = Kept::open(arguments.data.clone());
    let started = jiff::Zoned::now().strftime("%Y-%m-%d-%H%M%S").to_string();
    let path = kept.folder()?.join("logs").join(format!("{started}-{}.log", std::process::id()));
    let (log, child) = open(&path).ok()?;
    Some(watch(arguments, &kept, &path, &log, child))
}

fn open(path: &Path) -> Result<(File, Child)> {
    let folder = path.parent().context("no folder")?;
    fs::create_dir_all(folder)?;
    forget_oldest(folder);
    // The client always writes at the end, so what it wrote can be taken away while it goes on.
    let writes = OpenOptions::new().append(true).create(true).open(path)?;
    let log = OpenOptions::new().write(true).open(path)?;
    let child = Command::new(std::env::current_exe()?)
        .args(std::env::args_os().skip(1))
        .arg("--watched")
        .stdout(writes.try_clone()?)
        .stderr(writes)
        .spawn()?;
    Ok((log, child))
}

fn watch(arguments: &Arguments, kept: &Kept, path: &Path, log: &File, mut child: Child) -> Result<()> {
    let start = Instant::now();
    let (send, ended) = channel();
    thread::Builder::new().name("end".into()).spawn(move || send.send(child.wait()))?;
    let status = loop {
        match ended.recv_timeout(LOOK) {
            Ok(status) => break status?,
            Err(RecvTimeoutError::Timeout) => {
                if log.metadata().is_ok_and(|log| log.len() > LARGEST_LOG) {
                    log.set_len(0)?;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    };
    let ending = ending_of(status);
    if ending == Ending::Closed {
        return Ok(());
    }
    let written = crash::without_names(&end_of(path)?, &crash::names(kept));
    match ending {
        Ending::Failed => {
            if let Some(reason) = reason_of(&written) {
                tell(arguments, kept, reason, path);
            }
            Ok(())
        }
        Ending::Crashed(how) => Report::new(&how, start.elapsed(), written).keep(kept),
        Ending::Closed => Ok(()),
    }
}

fn ending_of(status: ExitStatus) -> Ending {
    match status.code() {
        // The last two are of who closes it from a console, and of a computer that turns off.
        Some(0 | -0x3FFF_FEC6 | 0x4001_0004) => Ending::Closed,
        Some(1) => Ending::Failed,
        Some(101) => Ending::Crashed("a mistake of the client".into()),
        Some(code) => Ending::Crashed(format!("code {code:#X}")),
        None => by_signal(status),
    }
}

#[cfg(unix)]
fn by_signal(status: ExitStatus) -> Ending {
    use std::os::unix::process::ExitStatusExt as _;
    match status.signal() {
        // Somebody asked it to end.
        Some(1 | 2 | 9 | 15) | None => Ending::Closed,
        Some(signal) => Ending::Crashed(format!("signal {signal}")),
    }
}

#[cfg(not(unix))]
fn by_signal(_: ExitStatus) -> Ending {
    Ending::Closed
}

fn forget_oldest(folder: &Path) {
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path());
    let mut logs: Vec<PathBuf> = files.filter(|path| path.extension().is_some_and(|end| end == "log")).collect();
    // Their names begin with the day.
    logs.sort_unstable();
    let most = (logs.len() + 1).saturating_sub(MOST_LOGS);
    for log in logs.iter().take(most) {
        // One that stays is taken away the next time.
        let _ = fs::remove_file(log);
    }
}

fn end_of(path: &Path) -> Result<String> {
    let mut bytes = Vec::new();
    File::open(path)?.take(LARGEST_LOG * 2).read_to_end(&mut bytes)?;
    let end = bytes.get(bytes.len().saturating_sub(TOLD)..).unwrap_or_default();
    Ok(String::from_utf8_lossy(end).into_owned())
}

/// What the client wrote when it gave up. Nothing when it was ended by somebody else.
fn reason_of(log: &str) -> Option<&str> {
    let (_, reason) = log.rsplit_once("Error: ")?;
    let end = reason.char_indices().nth(LONGEST_REASON).map_or(reason.len(), |(at, _)| at);
    reason.get(..end).map(str::trim)
}

/// There is no window of the client to say it: the one of the system does.
fn tell(arguments: &Arguments, kept: &Kept, reason: &str, log: &Path) {
    let chosen = kept.read("language").and_then(|language| Some(language.as_str()?.to_owned()));
    let language = arguments.language.clone().or(chosen).or_else(sys_locale::get_locale).unwrap_or_default();
    let language: String = language.chars().take_while(char::is_ascii_alphabetic).collect();
    let texts = read(&arguments.root.join("locales").join(language).join("crash.toml")).unwrap_or_default();
    let failed = texts.get("failed").and_then(toml::Value::as_str).unwrap_or("Kinetix could not go on.");
    show(&format!("{failed}\n\n{reason}\n\n{}", log.display()));
}

#[cfg(windows)]
fn show(text: &str) {
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Kinetix").set_description(text).show();
}

#[cfg(not(windows))]
fn show(text: &str) {
    eprintln!("{text}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_logs_stay() {
        let folder = std::env::temp_dir().join(format!("kinetix-logs-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for day in 10..25 {
            fs::write(folder.join(format!("2027-01-{day}-120000-1.log")), "").unwrap();
        }
        fs::write(folder.join("notes.txt"), "").unwrap();
        forget_oldest(&folder);
        let mut left: Vec<_> = fs::read_dir(&folder).unwrap().map(|file| file.unwrap().file_name()).collect();
        left.sort_unstable();
        // With the one that is about to begin there are ten.
        assert_eq!((left.len(), left[0].to_str()), (MOST_LOGS, Some("2027-01-16-120000-1.log")));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn why_it_gave_up_is_the_last_thing_that_it_wrote() {
        assert_eq!(
            reason_of("drawing\nError: no file\n\nCaused by:\n    gone\n"),
            Some("no file\n\nCaused by:\n    gone")
        );
        assert_eq!(reason_of("drawing with a card\n"), None);
        assert_eq!(reason_of(&format!("Error: {}", "ã".repeat(5_000))).unwrap().chars().count(), LONGEST_REASON);
    }

    #[cfg(windows)]
    #[test]
    fn what_the_player_or_the_system_closed_is_not_a_crash() {
        use std::os::windows::process::ExitStatusExt as _;
        let ending = |code| ending_of(ExitStatus::from_raw(code));
        assert!([0, 0xC000_013A, 0x4001_0004].into_iter().all(|code| ending(code) == Ending::Closed));
        assert_eq!(ending(1), Ending::Failed);
        assert_eq!(ending(0xC000_0005), Ending::Crashed("code 0xC0000005".into()));
        assert_eq!(ending(101), Ending::Crashed("a mistake of the client".into()));
    }
}
