// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What each attribute of the markup does to its element.

use super::Interface;
use super::bars::Panel;
use super::node::{Action, Binding, Limits, Target};
use crate::UiError;
use crate::error::unknown;
use crate::expression::{Expression, Scope};
use crate::markup::{Attribute, Element};
use crate::style::State;
use crate::value::{Store, Value};

/// Of an `item`.
const MOST_ZOOM: f32 = 8.0;

pub(super) const ATTRIBUTES: [&str; 46] = [
    "text",
    "class",
    "style",
    "if",
    "disabled",
    "checked",
    "toggle",
    "set",
    "to",
    "step",
    "drag",
    "limits",
    "grip",
    "dismiss",
    "moves",
    "closes",
    "value",
    "secret",
    "most",
    "escapes",
    "pages",
    "modal",
    "beside",
    "reveal",
    "main",
    "through",
    "of",
    "valued",
    "zoom",
    "pull",
    "behind",
    "hint",
    "soon",
    "repeats",
    "sweeps",
    "popup",
    "prompt",
    "shows",
    "panel",
    "carries",
    "sizes",
    "folds",
    "cell",
    "sector",
    "fixed",
    "multiline",
];

impl Interface {
    pub(super) fn read_attributes(
        &mut self,
        node: usize,
        element: &Element,
        attributes: &[Attribute],
        scope: &Scope,
        errors: &mut Vec<UiError>,
    ) {
        for attribute in attributes {
            let read = self
                .meaning(node, &attribute.name, &attribute.value, scope)
                .and_then(|value| self.read_attribute(node, &attribute.name, value, attributes, scope));
            if let Err(reason) = read {
                errors.push(UiError::new(&element.file, attribute.line, format!("{}: {reason}", attribute.name)));
            }
        }
    }

    fn read_attribute(
        &mut self,
        node: usize,
        name: &str,
        value: Expression,
        all: &[Attribute],
        scope: &Scope,
    ) -> Result<(), String> {
        let other = |name: &str| all.iter().find(|attribute| attribute.name == name);
        let target = match name {
            "text" if self.nodes[node].text.is_none() => return Err("only a label has text".into()),
            "text" if self.nodes[node].field.is_some() => return Err("an input has a 'value'".into()),
            "text" => Target::Text,
            "value" | "secret" | "most" | "prompt" | "fixed" | "multiline" => {
                let Some(field) = &mut self.nodes[node].field else {
                    return Err("only an input has it".into());
                };
                match (name, &value) {
                    ("value", Expression::Path(path)) => {
                        field.path.clone_from(path);
                        Target::Value
                    }
                    ("value", _) => return Err("needs a path between braces, such as {login.email}".into()),
                    ("secret", _) => Target::Secret,
                    ("prompt", _) => Target::Prompt,
                    ("fixed", _) => Target::Fixed,
                    ("multiline", _) => {
                        field.has_lines = true;
                        return Ok(());
                    }
                    (_, Expression::Literal(_)) => {
                        field.most = literal_number(&value)? as usize;
                        return Ok(());
                    }
                    _ => Target::Most,
                }
            }
            "main" => {
                let Some(field) = &mut self.nodes[node].field else {
                    return Err("only an input has it".into());
                };
                field.is_main = true;
                return Ok(());
            }
            // A component that was not given a thing or a picture shows none.
            "of" if matches!(self.nodes[node].tag.as_str(), "item" | "picture")
                && value == Expression::Literal(Value::Nil) =>
            {
                return Ok(());
            }
            "of" if self.nodes[node].tag == "item" => {
                let Expression::Path(path) = &value else {
                    return Err("needs the path of an item between braces, such as {inventory.head}".into());
                };
                self.nodes[node].thing = Some(path.clone());
                Target::Thing
            }
            "of" if self.nodes[node].tag == "picture" => {
                if let Expression::Literal(Value::Text(name)) = value {
                    self.nodes[node].drawn = Some(name);
                    return Ok(());
                }
                if !matches!(value, Expression::Path(_)) {
                    return Err("needs the name of a picture, such as minimap, or the path of one".into());
                }
                Target::Drawn
            }
            "of" if self.nodes[node].tag == "plot" => {
                let Expression::Path(path) = &value else {
                    return Err("needs the path of a list of numbers between braces".into());
                };
                self.nodes[node].plot = Some(path.clone());
                Target::Thing
            }
            "of" => {
                let Some(log) = &mut self.nodes[node].log else {
                    return Err("only 'lines', 'item', 'picture' and 'plot' have it".into());
                };
                let Expression::Path(path) = value else {
                    return Err("needs the path of a list between braces".into());
                };
                log.path = path;
                self.follow_logs(|_| true);
                return Ok(());
            }
            "through" => {
                self.nodes[node].through = true;
                return Ok(());
            }
            "behind" => {
                self.nodes[node].behind = true;
                return Ok(());
            }
            "pages" => {
                self.nodes[node].has_pages = true;
                return Ok(());
            }
            "escapes" => {
                self.nodes[node].escapes = true;
                return Ok(());
            }
            "beside" => {
                let Expression::Literal(modal) = value else { return Err("needs the name of a window".into()) };
                self.nodes[node].beside = modal.to_string();
                return Ok(());
            }
            "modal" => {
                self.nodes[node].modal = true;
                return Ok(());
            }
            "panel" => {
                self.nodes[node].panel = Some(Panel::default());
                return Ok(());
            }
            "popup" => {
                self.nodes[node].popup = true;
                return Ok(());
            }
            "soon" => {
                self.nodes[node].hints_soon = true;
                return Ok(());
            }
            "repeats" => {
                self.nodes[node].repeats = true;
                return Ok(());
            }
            "sweeps" => {
                self.nodes[node].sweeps = true;
                return Ok(());
            }
            "shows" => {
                for name in value.evaluate(&Store::default(), &self.locale).to_string().split_whitespace() {
                    self.nodes[node].state.set(State::named(name)?, true);
                }
                return Ok(());
            }
            "limits" if self.nodes[node].field.is_some() => {
                let limits = Limits::new(value)?;
                if let Some(field) = &mut self.nodes[node].field {
                    field.limits = Some(limits);
                }
                return Ok(());
            }
            "valued" if self.nodes[node].tag != "item" => return Err("only an item has it".into()),
            "valued" => Target::Valued,
            "zoom" if !["item", "picture"].contains(&self.nodes[node].tag.as_str()) => {
                return Err("only an item and a picture have it".into());
            }
            "zoom" => {
                let zoom = literal_number(&value)? as f32;
                if !(1.0..=MOST_ZOOM).contains(&zoom) {
                    return Err(format!("it goes from 1 to {MOST_ZOOM}"));
                }
                self.nodes[node].zoom = zoom;
                return Ok(());
            }
            "hint" => Target::Hint,
            "reveal" => Target::Reveal,
            "cell" => {
                self.nodes[node].cell = Some(None);
                Target::Cell
            }
            "sector" => {
                self.nodes[node].shaped = true;
                Target::Sector
            }
            "class" => Target::Class,
            "style" => Target::Style,
            "if" => Target::Shown,
            "disabled" => Target::Disabled,
            "checked" => Target::Checked,
            "to" | "limits" | "grip" => return Ok(()),
            "moves" | "closes" | "carries" | "sizes" | "folds" => {
                let action = match name {
                    "moves" => Action::MoveWindow,
                    "carries" => Action::Carry,
                    "sizes" => Action::Size,
                    "folds" => Action::Fold,
                    _ => Action::CloseWindow,
                };
                self.nodes[node].actions.push(action);
                return Ok(());
            }
            "toggle" | "set" | "drag" | "pull" | "step" | "dismiss" => {
                let limits = match other("limits") {
                    Some(attribute) => Limits::new(self.meaning(node, "limits", &attribute.value, scope)?)?,
                    None => Limits::default(),
                };
                let step = match other(if name == "step" { "to" } else { "" }) {
                    Some(attribute) => literal_number(&attribute.value)?,
                    None => 1.0,
                };
                let Expression::Path(path) = value else {
                    // A component whose value was not given has nothing to change.
                    return if value == Expression::Literal(Value::Nil) {
                        Ok(())
                    } else {
                        Err("needs a path between braces, such as {options.sound}".into())
                    };
                };
                let action = match name {
                    "toggle" => Action::Toggle(path),
                    "pull" => Action::Pull(path),
                    "set" => {
                        let to = other("to").ok_or("needs 'to' with the new value")?;
                        Action::Set(path, self.meaning(node, "to", &to.value, scope)?)
                    }
                    "step" => Action::Step { path, by: step, limits },
                    "drag" => {
                        let grip = other("grip").map_or(Ok(0.0), |grip| literal_number(&grip.value))?;
                        Action::Slide { path, limits, grip: grip as f32 }
                    }
                    _ => {
                        self.nodes[node].dismiss = Some(path);
                        return Ok(());
                    }
                };
                self.nodes[node].actions.push(action);
                return Ok(());
            }
            _ => return Err(unknown("attribute", name, ATTRIBUTES)),
        };
        self.nodes[node].bindings.push(Binding { target, value });
        self.refresh(node);
        Ok(())
    }
}

fn literal_number(value: &Expression) -> Result<f64, String> {
    match value {
        Expression::Literal(Value::Number(number)) => Ok(*number),
        Expression::Literal(Value::Text(text)) => text.parse().map_err(|_| format!("'{text}' is not a number")),
        _ => Err("needs a fixed number".into()),
    }
}
