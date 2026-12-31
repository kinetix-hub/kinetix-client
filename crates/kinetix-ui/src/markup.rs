// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Reads `.ui` files into elements. What they mean is decided when the tree is built.

use std::sync::Arc;

use crate::UiError;
use crate::expression::Expression;
use crate::value::Value;

/// Deeper than any real window; a file must not be able to exhaust the stack.
const DEEPEST: usize = 64;

#[derive(Debug, Clone)]
pub struct Element {
    pub tag: String,
    pub id: String,
    pub classes: Vec<String>,
    pub attributes: Vec<Attribute>,
    pub children: Vec<Element>,
    /// `for="skill in player.skills"`: one copy for each item of the list.
    pub repeat: Option<(String, Expression)>,
    pub file: Arc<str>,
    pub line: u32,
}

#[derive(Debug, Clone)]
pub struct Attribute {
    pub name: String,
    pub value: Expression,
    pub line: u32,
}

/// A reusable piece: `<component name="checkbox" props="text checked">`.
#[derive(Debug, Clone)]
pub struct Component {
    pub props: Vec<String>,
    /// Data of each copy, such as whether a list is open.
    pub locals: Vec<(String, Value)>,
    pub body: Element,
}

pub enum Document {
    Component(String, Component),
    Window(Element),
}

pub fn parse(file: &Arc<str>, source: &str) -> Result<Document, UiError> {
    let document =
        roxmltree::Document::parse(source).map_err(|error| UiError::new(file, error.pos().row, error.to_string()))?;
    let root = document.root_element();
    let line = |node: roxmltree::Node<'_, '_>| document.text_pos_at(node.range().start).row;
    let mut element = read(file, &document, root, 0)?;
    if element.tag != "component" {
        if element.id.is_empty() {
            return Err(UiError::new(file, line(root), "a window needs an id"));
        }
        return Ok(Document::Window(element));
    }
    let mut taken = |name: &str| {
        let index = element.attributes.iter().position(|attribute| attribute.name == name)?;
        Some(element.attributes.remove(index).value)
    };
    let mut words = |name: &str| match taken(name) {
        Some(Expression::Literal(Value::Text(text))) => text,
        _ => String::new(),
    };
    let name = words("name");
    if name.is_empty() {
        return Err(UiError::new(file, line(root), "a component needs a name"));
    }
    let props = words("props").split_whitespace().map(str::to_owned).collect();
    let locals = words("local");
    let locals = locals.split_whitespace().map(|local| {
        let (name, value) = local.split_once('=').unwrap_or((local, ""));
        let value = match value {
            "" => Value::Nil,
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            other => other.parse().map_or_else(|_| Value::Text(other.to_owned()), Value::Number),
        };
        (name.to_owned(), value)
    });
    let locals = locals.collect();
    element.tag.clone_from(&name);
    Ok(Document::Component(name, Component { props, locals, body: element }))
}

fn read(
    file: &Arc<str>,
    document: &roxmltree::Document<'_>,
    node: roxmltree::Node<'_, '_>,
    depth: usize,
) -> Result<Element, UiError> {
    let line = document.text_pos_at(node.range().start).row;
    if depth > DEEPEST {
        return Err(UiError::new(file, line, "too many elements inside each other"));
    }
    let mut element = Element {
        tag: node.tag_name().name().to_owned(),
        id: String::new(),
        classes: Vec::new(),
        attributes: Vec::new(),
        children: Vec::new(),
        repeat: None,
        file: file.clone(),
        line,
    };
    for attribute in node.attributes() {
        let line = document.text_pos_at(attribute.range().start).row;
        let failed = |reason: String| UiError::new(file, line, format!("{}: {reason}", attribute.name()));
        match attribute.name() {
            "id" => element.id = attribute.value().to_owned(),
            "class" if !attribute.value().contains('{') => {
                element.classes = attribute.value().split_whitespace().map(str::to_owned).collect()
            }
            "for" => {
                let (name, list) =
                    attribute.value().split_once(" in ").ok_or_else(|| failed("write it as 'item in list'".into()))?;
                let list = Expression::attribute(&format!("{{{list}}}")).map_err(failed)?;
                element.repeat = Some((name.trim().to_owned(), list));
            }
            name => element.attributes.push(Attribute {
                name: name.to_owned(),
                value: Expression::attribute(attribute.value()).map_err(failed)?,
                line,
            }),
        }
    }
    for child in node.children() {
        if child.is_element() {
            element.children.push(read(file, document, child, depth + 1)?);
        } else if child.is_text() && !child.text().unwrap_or_default().trim().is_empty() {
            let line = document.text_pos_at(child.range().start).row;
            return Err(UiError::new(file, line, "write texts in the 'text' attribute of a label"));
        }
    }
    Ok(element)
}
