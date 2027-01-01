// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is asked over the wheel: whether the changes stay, and the name of a preset.

use kinetix_ui::{Interface, Value};

use super::code::{self, Coded};
use super::presets::{self, Preset};
use crate::stage::Stage;

pub const QUESTION: &str = "wheel-question";
pub const NAMING: &str = "wheel-preset";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// Changes would be lost with the window.
    Close,
    /// Changes would be lost with another preset, which has this place.
    Change(usize),
    /// The code of the preset, or its address.
    Copy(String),
    Delete,
    /// The gem that would be gone.
    Dismantle(u16),
    /// The character has no wheel, but may see how it is.
    None {
        has_preview: bool,
    },
    /// The code that was read is of another time.
    Old,
    /// The presets are not as they were.
    Adjusted,
}

fn text(interface: &Interface, key: &str, name: &str) -> String {
    interface.translate(&format!("wheel.{key}"), &[("name", name.into())])
}

impl Question {
    /// Opens it, about the preset with this name. The first button is for Enter and the last one for Esc.
    pub fn open(&self, name: &str, has_address: bool, stage: &mut Stage) {
        let interface = &stage.interface;
        let own = |key: &str| text(interface, key, name);
        let common = |key: &str| interface.translate(&format!("common.{key}"), &[]);
        let yes_or_no = || vec![("yes", own("question.yes")), ("no", own("question.no"))];
        let ok = || vec![("ok", common("ok"))];
        let (title, about, answers) = match self {
            Self::Close => (own("question.save"), own("question.save-close"), yes_or_no()),
            Self::Change(_) => (own("question.save"), own("question.save-change"), yes_or_no()),
            Self::Copy(_) => {
                let address = has_address.then(|| ("url", own("question.url")));
                let all = [("code", own("question.code"))].into_iter().chain(address);
                (own("question.copy"), own("question.copy-text"), all.chain([("cancel", common("cancel"))]).collect())
            }
            Self::Delete => (own("question.delete"), own("question.delete-text"), yes_or_no()),
            Self::Dismantle(_) => (own("question.dismantle"), own("question.dismantle-text"), yes_or_no()),
            Self::None { has_preview } => {
                let all = match has_preview {
                    true => vec![("preview", own("preview")), ("cancel", common("cancel"))],
                    false => ok(),
                };
                let why = own("none");
                (own("title"), if *has_preview { format!("{why}\n\n{}", own("none-preview")) } else { why }, all)
            }
            Self::Old => (own("title"), own("presets.old"), ok()),
            Self::Adjusted => (own("title"), own("presets.adjusted"), ok()),
        };
        let answers =
            answers.into_iter().map(|(name, text)| Value::map([("name", name.into()), ("text", text.into())]));
        let parts = [("title", title.into()), ("text", about.into()), ("answers", Value::List(answers.collect()))];
        stage.change(QUESTION, Value::map(parts));
        stage.open_window(QUESTION);
    }
}

/// The window where a preset gets its name, and where a new one comes from.
#[derive(Debug, PartialEq, Eq)]
pub struct Naming {
    pub is_rename: bool,
    /// What was typed when it was last looked at.
    name: String,
    code: String,
    read: Option<Coded>,
}

/// Where a new preset comes from.
#[derive(Debug, PartialEq, Eq)]
pub enum Origin {
    Empty,
    Copy,
    Code(Box<Coded>),
}

fn path(name: &str) -> String {
    format!("{NAMING}.{name}")
}

impl Naming {
    /// `kind` is where a new one comes from: `empty`, `copy` or `import`. An empty one is to rename the current.
    pub fn open(kind: &str, current: &str, stage: &mut Stage) -> Self {
        let is_rename = kind.is_empty();
        let name = if is_rename { current } else { "" };
        let parts = [
            ("title", if is_rename { "rename" } else { "new" }.into()),
            ("is-rename", is_rename.into()),
            ("kind", kind.into()),
            ("name", name.into()),
            ("code", "".into()),
            ("current", current.into()),
        ];
        stage.change(NAMING, Value::map(parts));
        stage.open_window(NAMING);
        // Another than what is there, to look at it once.
        Self { is_rename, name: "\n".to_owned(), code: String::new(), read: None }
    }

    /// Checks what was typed.
    pub fn look(&mut self, all: &[Preset], vocation: u8, stage: &mut Stage) {
        let (name, code) = (stage.text(&path("name")), stage.text(&path("code")));
        if code != self.code {
            stage.change(&path("kind"), "import".into());
            self.read = code::read(&code);
            self.code = code;
        }
        let is_import = stage.text(&path("kind")) == "import";
        let problem = match &self.read {
            _ if !is_import => "",
            None => "bad-code",
            Some(read) if read.vocation != vocation => "bad-vocation",
            Some(_) => "",
        };
        let is_good = presets::is_good_name(all, &name);
        self.name = name;
        let can_agree = is_good && problem.is_empty();
        for (name, value) in
            [("bad-name", (!is_good).into()), ("problem", problem.into()), ("can-agree", can_agree.into())]
        {
            if stage.value(&path(name)) != value {
                stage.change(&path(name), value);
            }
        }
    }

    /// The name, and where the preset comes from. `None` when something is wrong with them.
    pub fn agreed(&self, stage: &Stage) -> Option<(String, Origin)> {
        if !stage.is_true(&path("can-agree")) {
            return None;
        }
        let origin = match stage.text(&path("kind")).as_str() {
            "import" => Origin::Code(Box::new(self.read.clone()?)),
            "copy" => Origin::Copy,
            _ => Origin::Empty,
        };
        Some((self.name.clone(), origin))
    }
}
