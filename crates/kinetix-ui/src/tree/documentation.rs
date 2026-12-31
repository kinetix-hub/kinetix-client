// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is written in `docs/` is what the client takes, no more and no less.

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::attributes::ATTRIBUTES;
use super::build::{DOCKS, PLAIN_TAGS};
use super::*;
use crate::expression::FUNCTIONS;
use crate::style::{STATES, property};

fn project() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn page(name: &str) -> String {
    std::fs::read_to_string(project().join("docs").join(name)).unwrap()
}

/// What is between `` ` `` in a part of a line.
fn quoted(cell: &str) -> impl Iterator<Item = &str> {
    cell.split('`').skip(1).step_by(2)
}

/// The names in the first column of every table that begins with this title.
fn listed(page: &str, title: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut inside = false;
    for line in page.lines() {
        let first = line.strip_prefix('|').and_then(|line| line.split('|').next());
        inside = first.is_some_and(|first| inside || first.trim() == title);
        names.extend(first.filter(|_| inside).into_iter().flat_map(quoted).map(str::to_owned));
    }
    names
}

fn set<'a>(names: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    names.into_iter().map(str::to_owned).collect()
}

#[test]
fn everything_of_a_window_is_documented() {
    let windows = page("windows.md");
    assert_eq!(listed(&windows, "Element"), set(PLAIN_TAGS));
    // These are read before the others, by the file or by the window.
    let first = ["id", "for", "dock", "name", "props", "local"];
    assert_eq!(listed(&windows, "Attribute"), set(ATTRIBUTES.into_iter().chain(first)));
    DOCKS.iter().for_each(|dock| assert!(windows.contains(&format!("`{dock}`")), "{dock}"));
    FUNCTIONS.iter().for_each(|name| assert!(windows.contains(&format!("| `{name}`: ")), "{name}"));
}

#[test]
fn everything_of_a_style_is_documented() {
    let styles = page("styles.md");
    assert_eq!(listed(&styles, "Property"), set(property::NAMES.iter().copied()));
    let states = listed(&styles, "Written").into_iter().filter_map(|name| name.strip_prefix(':').map(str::to_owned));
    assert_eq!(states.collect::<BTreeSet<_>>(), set(STATES.iter().map(|(name, _)| *name)));
}

#[test]
fn every_event_is_documented() {
    assert_eq!(listed(&page("scripts.md"), "Event"), set(EVENTS));
}

#[test]
fn every_component_is_documented_with_what_it_is_given() {
    let library = Library::load(&project().join("interface"), &project().join("locales")).unwrap();
    let text = page("components.md");
    let of_windows = |file: &str| file.starts_with("windows/") || file.contains(".example.");
    for (name, component) in library.components.iter().filter(|(_, one)| !of_windows(&one.body.file)) {
        let quoted = format!("`{name}`");
        let line = text.lines().find(|line| line.contains(&quoted)).unwrap_or_else(|| panic!("{name}"));
        // The parts of a table are in a paragraph, and not in one line.
        let place = if name.starts_with("table") { text.as_str() } else { line };
        component.props.iter().for_each(|prop| assert!(place.contains(&format!("`{prop}`")), "{name} {prop}"));
    }
    let known = |name: &String| library.components.contains_key(name);
    assert_eq!(listed(&text, "Component").into_iter().find(|name| !known(name)), None);
}
