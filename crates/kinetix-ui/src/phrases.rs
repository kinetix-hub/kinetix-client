// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the server says in English, in another language. The server sends whole sentences, so each one is recognized
//! by its form: `"{n} loses {d} mana." = "{1} perde {2} de mana."`.

use std::collections::BTreeMap;
use std::ops::ControlFlow;

/// What can be in the place of a part.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// `{n}`: a name, shown without its English article.
    Name,
    /// `{d}`: digits, with or without separators.
    Number,
    /// `{s}`: anything.
    Any,
    /// `{t}`: a term or a time, which is also translated.
    Term,
    /// `{p}`: the "s" of a plural, which may not be there. It does not count as a part.
    Plural,
}

#[derive(Debug, Clone, PartialEq)]
enum Piece {
    Fixed(String),
    Part(Kind),
}

#[derive(Debug, Clone, PartialEq)]
struct Template {
    pieces: Vec<Piece>,
    /// Letters that do not change. The form with more of them says more about the sentence, and is tried first.
    fixed: usize,
    translation: Vec<Shown>,
}

#[derive(Debug, Clone, PartialEq)]
enum Shown {
    Fixed(String),
    /// Kind and place of the part.
    Part(Kind, usize),
}

/// Sentences with parts are looked for one by one; the others are found at once.
#[derive(Debug, Clone, Default)]
struct Group {
    whole: BTreeMap<String, String>,
    templates: Vec<Template>,
}

#[derive(Debug, Clone, Default)]
pub struct Phrases {
    texts: Group,
    /// Sentences that only exist when the player looks at something.
    look: Group,
    terms: BTreeMap<String, String>,
    words: BTreeMap<String, String>,
}

/// How much is tried for one sentence before it stays in English. What comes from the server may be anything.
const MOST_TRIES: usize = 20_000;
/// Texts longer than this are not sentences.
const LONGEST: usize = 4_096;

impl Phrases {
    /// Adds what is written in a file, in its tables `texts`, `look`, `terms` and `words`.
    pub fn add(&mut self, table: toml::Table) -> Result<(), String> {
        for (name, inner) in table {
            let toml::Value::Table(inner) = inner else { return Err(format!("'{name}' must be a table")) };
            for (english, own) in inner {
                let toml::Value::String(own) = own else { return Err(format!("'{english}' must be a text")) };
                match name.as_str() {
                    "texts" => self.texts.add(english, own)?,
                    "look" => self.look.add(english, own)?,
                    "terms" => _ = self.terms.insert(english, own),
                    "words" => _ = self.words.insert(english, own),
                    _ => return Err(crate::error::unknown("table", &name, ["texts", "look", "terms", "words"])),
                }
            }
        }
        Ok(())
    }

    /// The text in this language. What is not known stays as it came.
    pub fn translate(&self, text: &str, number: &impl Fn(&str) -> String) -> String {
        if text.len() > LONGEST || (self.texts.templates.is_empty() && self.texts.whole.is_empty()) {
            return text.to_owned();
        }
        let lines = text.split('\n').map(|line| self.line(line, number).unwrap_or_else(|| line.to_owned()));
        lines.collect::<Vec<_>>().join("\n")
    }

    fn line(&self, line: &str, number: &impl Fn(&str) -> String) -> Option<String> {
        let is_look = line.starts_with("You see ") && line.contains(". ");
        if !is_look {
            return self.sentence(&self.texts, line, number);
        }
        // Several sentences, each one on its own.
        let known = |sentence: &str| {
            let found = self.sentence(&self.texts, sentence, number);
            found.or_else(|| self.sentence(&self.look, sentence, number)).unwrap_or_else(|| sentence.to_owned())
        };
        let count = line.matches(". ").count();
        let sentences = line.split(". ").enumerate();
        let whole = sentences.map(|(at, sentence)| if at < count { format!("{sentence}.") } else { sentence.into() });
        Some(whole.map(|sentence| known(&sentence)).collect::<Vec<_>>().join(" "))
    }

    fn sentence(&self, group: &Group, text: &str, number: &impl Fn(&str) -> String) -> Option<String> {
        if let Some(own) = group.whole.get(text) {
            return Some(own.clone());
        }
        let mut tries = MOST_TRIES;
        for template in &group.templates {
            let Some(parts) = template.read(text, &mut tries) else { continue };
            let shown = template.translation.iter().map(|piece| match piece {
                Shown::Fixed(text) => text.clone(),
                Shown::Part(kind, at) => self.part(*kind, parts.get(*at).copied().unwrap_or_default(), number),
            });
            let shown: String = shown.collect();
            let mut letters = shown.chars();
            return Some(
                letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect()),
            );
        }
        None
    }

    fn part(&self, kind: Kind, part: &str, number: &impl Fn(&str) -> String) -> String {
        match kind {
            Kind::Name => {
                let article = ["a ", "an ", "A ", "An ", "the "].iter().find_map(|article| part.strip_prefix(article));
                article.unwrap_or(part).to_owned()
            }
            Kind::Number => number(part),
            Kind::Term => self.terms.get(part).cloned().unwrap_or_else(|| {
                let words = part.split_inclusive(|letter: char| !letter.is_ascii_alphabetic());
                let own = words.map(|word| {
                    let end = word.trim_end_matches(|letter: char| !letter.is_ascii_alphabetic());
                    let rest = word.strip_prefix(end).unwrap_or_default();
                    format!("{}{rest}", self.words.get(end).map_or(end, String::as_str))
                });
                own.collect()
            }),
            Kind::Any | Kind::Plural => part.to_owned(),
        }
    }
}

impl Group {
    fn add(&mut self, english: String, own: String) -> Result<(), String> {
        let pieces = read(&english)?;
        let kinds = pieces.iter().filter_map(|piece| match piece {
            Piece::Part(Kind::Plural) | Piece::Fixed(_) => None,
            Piece::Part(kind) => Some(*kind),
        });
        let kinds: Vec<_> = kinds.collect();
        if kinds.is_empty() && !pieces.iter().any(|piece| matches!(piece, Piece::Part(_))) {
            self.whole.insert(english, own);
            return Ok(());
        }
        let mut translation = Vec::new();
        for (text, name) in split(&own)? {
            translation.push(Shown::Fixed(text.to_owned()));
            let Some(name) = name else { continue };
            let at = name.parse::<usize>().ok().and_then(|number| number.checked_sub(1));
            let part = at.and_then(|at| Some(Shown::Part(*kinds.get(at)?, at)));
            translation.push(part.ok_or_else(|| format!("'{english}' has no part {{{name}}}"))?);
        }
        let fixed = pieces.iter().map(|piece| if let Piece::Fixed(text) = piece { text.len() } else { 0 }).sum();
        // With the same number of letters, the order of the files decides.
        let place = self.templates.partition_point(|other| other.fixed >= fixed);
        self.templates.insert(place, Template { pieces, fixed, translation });
        Ok(())
    }
}

/// A text before each `{name}`, and what comes after the last one.
fn split(text: &str) -> Result<Vec<(&str, Option<&str>)>, String> {
    let (mut parts, mut rest) = (Vec::new(), text);
    while let Some((before, inside)) = rest.split_once('{') {
        let (name, after) = inside.split_once('}').ok_or_else(|| format!("'{{' without its '}}' in '{text}'"))?;
        parts.push((before, Some(name)));
        rest = after;
    }
    parts.push((rest, None));
    Ok(parts)
}

fn read(english: &str) -> Result<Vec<Piece>, String> {
    let mut pieces = Vec::new();
    for (text, name) in split(english)? {
        if !text.is_empty() {
            pieces.push(Piece::Fixed(text.to_owned()));
        }
        pieces.extend(match name {
            None => None,
            Some("n") => Some(Piece::Part(Kind::Name)),
            Some("d") => Some(Piece::Part(Kind::Number)),
            Some("s") => Some(Piece::Part(Kind::Any)),
            Some("t") => Some(Piece::Part(Kind::Term)),
            Some("p") => Some(Piece::Part(Kind::Plural)),
            Some(name) => return Err(format!("'{{{name}}}' in '{english}' is none of n, d, s, t and p")),
        });
    }
    Ok(pieces)
}

impl Template {
    /// The parts of a text that has this form.
    fn read<'a>(&self, text: &'a str, tries: &mut usize) -> Option<Vec<&'a str>> {
        // Almost every form ends here.
        let has_all = self.pieces.iter().all(|piece| match piece {
            Piece::Fixed(fixed) => text.contains(fixed.as_str()),
            Piece::Part(_) => true,
        });
        let mut parts = Vec::new();
        (has_all && fits(&self.pieces, text, &mut parts, tries)).then_some(parts)
    }
}

fn fits<'a>(pieces: &[Piece], text: &'a str, parts: &mut Vec<&'a str>, tries: &mut usize) -> bool {
    let Some(left) = tries.checked_sub(1) else { return false };
    *tries = left;
    let Some((piece, rest)) = pieces.split_first() else { return text.is_empty() };
    let kind = match piece {
        Piece::Fixed(fixed) => {
            return text.strip_prefix(fixed.as_str()).is_some_and(|text| fits(rest, text, parts, tries));
        }
        Piece::Part(Kind::Plural) => {
            let many = text.strip_prefix('s').is_some_and(|text| fits(rest, text, parts, tries));
            return many || fits(rest, text, parts, tries);
        }
        Piece::Part(kind) => *kind,
    };
    let mut check = |end: usize| {
        let Some((part, after)) = text.split_at_checked(end) else { return ControlFlow::Continue(()) };
        // A name never has the end of a sentence inside: the text is another one.
        if kind == Kind::Name && part.contains(". ") {
            return ControlFlow::Break(false);
        }
        let known = parts.len();
        parts.push(part);
        if fits(rest, after, parts, tries) {
            return ControlFlow::Break(true);
        }
        parts.truncate(known);
        if *tries == 0 { ControlFlow::Break(false) } else { ControlFlow::Continue(()) }
    };
    let result = match (kind, rest.first()) {
        (Kind::Number, _) => {
            let end = text.find(|letter: char| !matches!(letter, '0'..='9' | ',' | '.')).unwrap_or(text.len());
            let digits = text.get(..end).unwrap_or_default();
            digits.rmatch_indices(|letter: char| letter.is_ascii_digit()).try_for_each(|(at, _)| check(at + 1))
        }
        (_, None) => check(text.len()),
        (_, Some(Piece::Fixed(fixed))) => {
            let mut from = 0;
            let next = std::iter::from_fn(|| {
                let at = from + text.get(from..)?.find(fixed.as_str())?;
                from = at + text.get(at..)?.chars().next().map_or(1, char::len_utf8);
                Some(at)
            });
            next.into_iter().try_for_each(&mut check)
        }
        _ => (0..=text.len()).try_for_each(check),
    };
    result == ControlFlow::Break(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phrases(text: &str) -> Phrases {
        let mut phrases = Phrases::default();
        phrases.add(text.parse().unwrap()).unwrap();
        phrases
    }

    const SOME: &str = r#"
[texts]
"Nothing happens." = "Nada acontece."
"{n} loses {d} mana{p}." = "{1} perde {2} de mana."
"{n} loses {d} mana{p} due to {n}." = "{1} perde {2} de mana por {3}."
"You see {n}." = "você vê {1}."
"Wait {t}." = "Espere {1}."
"{s} and {s}" = "{2} e {1}"
[look]
"He is {n}." = "Ele é {1}."
[terms]
"axe fighting" = "machado"
[words]
hours = "horas"
and = "e"
minute = "minuto"
"#;

    fn say(text: &str) -> String {
        phrases(SOME).translate(text, &|number| format!("<{number}>"))
    }

    #[test]
    fn sentences_are_known_by_their_form() {
        assert_eq!(say("Nothing happens."), "Nada acontece.");
        assert_eq!(say("A rat loses 1,250 mana."), "Rat perde <1,250> de mana.");
        // The form that says more comes first, wherever it is in the file.
        assert_eq!(say("The rat loses 12 manas due to an elf."), "The rat perde <12> de mana por elf.");
        assert_eq!(say("Nothing happens.\nWho knows.\nNothing happens."), "Nada acontece.\nWho knows.\nNada acontece.");
        assert_eq!(say("Wait 2 hours, 5 and 1 minute."), "Espere 2 horas, 5 e 1 minuto.");
        assert_eq!(say("Wait axe fighting."), "Espere machado.");
        assert_eq!(say("a and b and c"), "B and c e a");
        assert_eq!(say(""), "");
    }

    #[test]
    fn the_look_has_many_sentences_and_a_name_only_one() {
        assert_eq!(say("You see Ana. He is a knight. Hm. He is x"), "Você vê Ana. Ele é knight. Hm. He is x");
        assert_eq!(say("He is a knight."), "He is a knight.");
        assert_eq!(say("One. Two loses 5 mana."), "One. Two loses 5 mana.");
    }

    #[test]
    fn a_text_made_to_take_long_stays_in_english() {
        let form = "[texts]\n'{s}a{s}a{s}a{s}a{s}a{s}b' = '{1}'";
        let text = "a".repeat(LONGEST - 1);
        let start = std::time::Instant::now();
        assert_eq!(phrases(form).translate(&text, &str::to_owned), text);
        assert_eq!(phrases(form).translate(&format!("{text}c b!"), &str::to_owned).len(), text.len() + 4);
        assert!(start.elapsed().as_secs() < 2);
        assert_eq!(say("é loses ü mana."), "é loses ü mana.");
    }

    #[test]
    fn mistakes_in_the_files_are_explained() {
        let mistake = |text: &str| Phrases::default().add(text.parse().unwrap()).unwrap_err();
        assert!(mistake("[texts]\n'{x}' = ''").contains("none of"));
        assert!(mistake("[texts]\n'{n}' = '{2}'").contains("no part"));
        assert!(mistake("[texts]\n'{n' = 'a'").contains("without"));
        assert!(mistake("[text]\na = 'a'").contains("texts"));
        assert!(mistake("a = 'a'").contains("table"));
    }
}
