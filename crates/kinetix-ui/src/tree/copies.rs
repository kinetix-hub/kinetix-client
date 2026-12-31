// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Windows that can be open more than once, as the ones of containers. `for="bag in bags"` in the window says where the
//! data of each one is, and each one is known by the name of the window and what it shows: `bag#3` shows `bags.3`.

use std::rc::Rc;

use super::Interface;
use crate::expression::{Expression, Scope};
use crate::markup::Element;

const MARK: char = '#';

/// The name of one of the windows that show parts of the same data.
pub fn copy_of(window: &str, part: impl std::fmt::Display) -> String {
    format!("{window}{MARK}{part}")
}

/// The name that all the copies of a window have in the files.
pub(super) fn file_name(window: &str) -> &str {
    window.split_once(MARK).map_or(window, |(name, _)| name)
}

pub(super) fn is_copy(window: &str) -> bool {
    window.contains(MARK)
}

impl Interface {
    /// Takes the `for` out of a window and returns where the data of this copy is.
    pub(super) fn part_of(&self, window: &str, element: &mut Element) -> Result<Option<(Scope, String)>, String> {
        let part = window.split_once(MARK).map(|(_, part)| part).filter(|part| !part.is_empty());
        let Some((name, list)) = element.repeat.take() else {
            return if part.is_some() { Err("only a window with 'for' opens more than once".into()) } else { Ok(None) };
        };
        let list = match self.library.owner(&element.id) {
            Some(owner) => owner.allow("", list)?,
            None => list,
        };
        let Expression::Path(list) = list else { return Err("'for' needs the path of a list".into()) };
        let part = part.or(self.checking.then_some("0")).ok_or("which part of the data it shows is missing")?;
        let path = format!("{list}.{part}");
        Ok(Some((vec![(name, Expression::Path(path.clone()))], path)))
    }

    /// From here on, this is the name of everything in the window.
    pub(super) fn name_copy(&mut self, window: &str, path: String, node: usize) {
        let name: Rc<str> = window.into();
        self.nodes[node].item = Some(path);
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            self.nodes[node].window = name.clone();
            pending.extend(&self.nodes[node].children);
        }
    }
}
