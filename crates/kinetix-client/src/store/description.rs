// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the server tells about a product. A line may begin with the name of an icon, which also says something that is
//! the same for many products.

use kinetix_ui::Value;

use crate::stage::Stage;

/// The names of the icons, and the place of each one in their image.
const ICONS: [(&str, u32); 17] = [
    ("info", 0),
    ("character", 1),
    ("usablebyall", 2),
    ("box", 3),
    ("storeinbox", 4),
    ("house", 5),
    ("once", 6),
    ("limit", 6),
    ("backtoinbox", 7),
    ("vocationlevelcheck", 8),
    ("speedboost", 9),
    ("activated", 10),
    ("battlesign", 11),
    ("capacity", 12),
    ("use", 13),
    ("transferableprice", 14),
    ("account", 15),
];
/// At the end of the name when it says nothing.
const ONLY_ICON: &str = "icon";

/// The lines, each with its `text`, and with `icon` when it has one.
pub fn shown(text: &str, stage: &Stage) -> Value {
    Value::List(text.trim().lines().map(|line| line_of(line, stage)).collect())
}

fn line_of(line: &str, stage: &Stage) -> Value {
    let line = plain(line);
    let Some((icon, told, rest)) = marked(&line, stage) else {
        return Value::map([("text", stage.interface.server_text(line.trim()).into())]);
    };
    let rest = stage.interface.server_text(rest.trim());
    let parts: Vec<_> = [told, rest].into_iter().filter(|part| !part.is_empty()).collect();
    Value::map([("icon", icon.into()), ("text", parts.join(" ").into())])
}

/// The icon at the beginning of a line, what it says and what comes after it.
fn marked<'a>(line: &'a str, stage: &Stage) -> Option<(u32, String, &'a str)> {
    let (tag, rest) = line.trim_start().strip_prefix('{')?.split_once('}')?;
    let (name, number) = tag.split_once('|').unwrap_or((tag, ""));
    let name = name.to_ascii_lowercase();
    let icon_of = |name: &str| ICONS.iter().find(|(known, _)| *known == name).map(|(_, icon)| *icon);
    if let Some(icon) = name.strip_suffix(ONLY_ICON).and_then(icon_of) {
        return Some((icon, String::new(), rest));
    }
    let icon = icon_of(&name)?;
    let says_nothing = icon == 0;
    let told = if says_nothing {
        String::new()
    } else {
        stage.interface.translate(&format!("store.about.{name}"), &[("number", number.into())])
    };
    Some((icon, told, rest))
}

/// Without the marks of the letters, as `<i>`, which are not shown.
fn plain(line: &str) -> String {
    let mut told = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('<') {
        told.push_str(before);
        let Some((mark, after_mark)) = after.split_once('>').filter(|(mark, _)| is_mark(mark)) else {
            told.push('<');
            rest = after;
            continue;
        };
        if mark.starts_with("br") {
            told.push(' ');
        }
        rest = after_mark;
    }
    told.push_str(rest);
    with_letters(&told)
}

/// With the letters that came as their numbers, as `&#8226;`.
fn with_letters(line: &str) -> String {
    let mut told = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((before, after)) = rest.split_once("&#") {
        told.push_str(before);
        let letter = after.split_once(';').and_then(|(number, rest)| Some((number.parse().ok()?, rest)));
        let letter = letter.and_then(|(number, rest)| Some((char::from_u32(number)?, rest)));
        let Some((letter, after_letter)) = letter.filter(|(letter, _)| !letter.is_control()) else {
            told.push_str("&#");
            rest = after;
            continue;
        };
        told.push(letter);
        rest = after_letter;
    }
    told.push_str(rest);
    told
}

fn is_mark(mark: &str) -> bool {
    let name = mark.trim_start_matches('/').trim_end_matches('/').trim();
    matches!(name, "i" | "b" | "u" | "br" | "p" | "em" | "strong") || name.starts_with("font")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_marks_of_letters_are_taken_out() {
        assert_eq!(plain("<i>Refills <b>all</b></i>"), "Refills all");
        assert_eq!(plain("a < b and c > d"), "a < b and c > d");
        assert_eq!(plain("one<br/>two <font color='red'>three</font> <"), "one two three <");
        assert_eq!(plain("&#8226; more &#7; &#x; &# &#99999999;"), "\u{2022} more &#7; &#x; &# &#99999999;");
    }
}
