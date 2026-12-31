// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! In which language the client is: the one the player chose, or the one of the system the first time.

use kinetix_ui::Value;

use crate::settings::Kept;
use crate::stage::Stage;

const PART: &str = "language";

pub struct Language {
    kept: Option<Kept>,
    /// The one in use the last time it was looked at.
    seen: String,
}

impl Language {
    /// `asked` comes with the program and is not remembered.
    pub fn open(kept: Option<Kept>, asked: Option<&str>, stage: &mut Stage) -> Self {
        // Proofs without a folder of their own are always in the same language.
        let system = kept.as_ref().and_then(|_| sys_locale::get_locale());
        Self::choose(kept, asked, system.as_deref(), stage)
    }

    fn choose(kept: Option<Kept>, asked: Option<&str>, system: Option<&str>, stage: &mut Stage) -> Self {
        if let Some(system) = system {
            stage.set_language(system);
            // What "Reset" goes back to.
            stage.change("defaults.language", Value::Text(stage.interface.language().to_owned()));
        }
        let chosen = kept.as_ref().and_then(|kept| Some(kept.read(PART)?.as_str()?.to_owned()));
        if let Some(language) = asked.or(chosen.as_deref()) {
            stage.set_language(language);
        }
        Self { kept, seen: stage.interface.language().to_owned() }
    }

    /// Remembers what the player chose.
    pub fn update(&mut self, stage: &Stage) {
        let language = stage.interface.language();
        if language == self.seen {
            return;
        }
        language.clone_into(&mut self.seen);
        if let Some(kept) = &self.kept
            && let Err(error) = kept.keep(PART, Some(language.into()))
        {
            eprintln!("the language could not be saved: {error:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arguments::Arguments;

    const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

    fn stage() -> Stage {
        let given = ["--root", PROJECT, "--open", "login"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        stage.update();
        stage
    }

    fn shows(stage: &Stage, text: &str) -> bool {
        stage.interface.texts().any(|shown| shown.contains(text))
    }

    /// A sentence that another one takes the place of would never be shown.
    #[test]
    fn every_sentence_of_the_server_is_translated_as_written() {
        let mut stage = stage();
        stage.set_language("pt");
        let folder = std::path::Path::new(PROJECT).join("locales/pt/server");
        let mut count = 0;
        for file in std::fs::read_dir(folder).unwrap() {
            let table: toml::Table = std::fs::read_to_string(file.unwrap().path()).unwrap().parse().unwrap();
            for (group, inner) in table.iter().filter(|(group, _)| matches!(group.as_str(), "texts" | "look")) {
                for (english, own) in inner.as_table().unwrap() {
                    let (mut said, mut expected, mut part) = (String::new(), own.as_str().unwrap().to_owned(), 0);
                    let mut rest = english.as_str();
                    while let Some((before, inside)) = rest.split_once('{') {
                        let (kind, after) = inside.split_once('}').unwrap();
                        part += usize::from(kind != "p");
                        let (sample, shown) = match kind {
                            "n" => (format!("a Rat{part}"), format!("Rat{part}")),
                            "d" => (format!("{part}"), format!("{part}")),
                            "t" => (format!("{part} hours"), format!("{part} horas")),
                            "p" => ("s".to_owned(), String::new()),
                            _ => (format!("Zed{part}"), format!("Zed{part}")),
                        };
                        said += before;
                        said += &sample;
                        if kind != "p" {
                            expected = expected.replace(&format!("{{{part}}}"), &shown);
                        }
                        rest = after;
                    }
                    said += rest;
                    let mut found = stage.interface.server_text(&said);
                    if group == "look" {
                        found = stage.interface.server_text(&format!("You see x. {said}"));
                        let start = stage.interface.server_text("You see x.");
                        found = found.strip_prefix(&start).unwrap().trim_start().to_owned();
                    }
                    if found.to_lowercase() != expected.to_lowercase() {
                        println!("{said}\n  is      {found}\n  and not {expected}");
                        count += 1;
                    }
                }
            }
        }
        assert_eq!(count, 0);
    }

    #[test]
    fn the_system_decides_until_the_player_chooses() {
        let folder = std::env::temp_dir().join(format!("kinetix-language-{}", std::process::id()));
        let kept = || Some(Kept::open(Some(folder.clone())));
        let open = |asked: Option<&str>, system: &str| {
            let mut stage = stage();
            let language = Language::choose(kept(), asked, Some(system), &mut stage);
            (stage, language)
        };
        for (system, expected) in
            [("pt-BR", "pt"), ("pt_PT", "pt"), ("PT", "pt"), ("en-US", "en"), ("ja-JP", "en"), ("", "en")]
        {
            assert_eq!(open(None, system).0.interface.language(), expected, "{system}");
        }
        assert_eq!(open(Some("en"), "pt-BR").0.interface.language(), "en");

        let (mut stage, mut language) = open(None, "pt-BR");
        stage.update();
        assert!(shows(&stage, "Senha:"));
        // In the login itself, before there is an account.
        stage.click("#language .head").unwrap();
        stage.update();
        assert!(shows(&stage, "English"));
        stage.click("#language .item").unwrap();
        stage.update();
        stage.update();
        language.update(&stage);
        assert!(shows(&stage, "Password:"));
        assert_eq!(open(None, "pt-BR").0.interface.language(), "en");
        assert_eq!(open(None, "pt-BR").0.text("defaults.language"), "pt");
        std::fs::write(folder.join("settings.toml"), "language = 'xx'").unwrap();
        assert_eq!(open(None, "pt-BR").0.interface.language(), "pt");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
