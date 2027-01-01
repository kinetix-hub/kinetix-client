// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The part of CSS the interface understands. What is not here gives an error with file and line.

pub(crate) mod property;
mod selector;
mod sheet;
mod token;

use std::sync::Arc;

use kinetix_render::Color;

pub use property::{Setter, declaration};
pub use selector::{Matched, STATES, Selector, State};
pub use sheet::Sheet;
pub use token::{Token, Variables, read as read_tokens};

/// How an element looks and is placed, after every rule was applied.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub layout: taffy::Style,
    pub text: TextLook,
    pub background: Color,
    pub background_image: Option<Arc<str>>,
    pub background_position: (f32, f32),
    pub background_repeat: bool,
    /// How many times larger than the image is.
    pub background_scale: f32,
    /// Its image is seen without any color.
    pub is_grey: bool,
    /// What each point of the image is multiplied by.
    pub background_tint: Color,
    pub border_color: Color,
    /// Image whose corners stay whole while sides and middle repeat.
    pub border_image: Option<Arc<str>>,
    /// Size of its corners: top, right, bottom, left.
    pub border_slice: [f32; 4],
    /// Its middle is made as large as the element instead of repeated.
    pub border_stretch: bool,
    pub opacity: f32,
    /// Its color and its image are added to what is behind.
    pub is_light: bool,
    pub z_index: i32,
    /// Track, handle, up button and down button.
    pub scrollbar: Option<[Arc<str>; 6]>,
    pub ellipsis: bool,
    /// Behind the letters that are chosen in a field.
    pub selection: Color,
    /// What an empty field shows.
    pub prompt: Color,
    /// The bar of a list is there even when everything fits.
    pub always_scrolls: bool,
    /// At its top, where only its bar is, and not what is inside it.
    pub scroll_padding: f32,
    pub cursor: Cursor,
    pub sounds: Sounds,
}

/// What is heard, by the numbers that the sounds of the game have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sounds {
    /// When it is pressed and when it is let go.
    pub click: Option<(u32, u32)>,
    /// The same for the two buttons of the bars of what is inside.
    pub scrollbar: Option<(u32, u32)>,
    /// When the window opens.
    pub open: Option<u32>,
}

/// How the pointer of the mouse looks over an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cursor {
    #[default]
    Arrow,
    /// What is there can be pulled up and down.
    ResizeVertical,
}

/// What the elements inside inherit.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLook {
    pub color: Color,
    /// Around the letters.
    pub outline: Color,
    /// Of what is between two `*`, which are only seen without it.
    pub mark: Color,
    /// The marked words say their own colors.
    pub has_colors: bool,
    pub families: Arc<[String]>,
    pub size: f32,
    pub weight: u16,
    pub line_height: f32,
    /// 0 for left, 0.5 for center, 1 for right.
    pub align: f32,
    pub wrap: bool,
    /// Read from below to above, in one line.
    pub is_turned: bool,
}

impl Default for TextLook {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            outline: Color::TRANSPARENT,
            mark: Color::TRANSPARENT,
            has_colors: false,
            families: Arc::new([]),
            size: 11.0,
            weight: 400,
            line_height: 14.0,
            align: 0.0,
            wrap: true,
            is_turned: false,
        }
    }
}

impl Style {
    pub fn inheriting(text: &TextLook) -> Self {
        Self {
            layout: taffy::Style::default(),
            text: text.clone(),
            background: Color::TRANSPARENT,
            background_image: None,
            background_position: (0.0, 0.0),
            background_repeat: true,
            background_scale: 1.0,
            is_grey: false,
            background_tint: Color::WHITE,
            border_color: Color::TRANSPARENT,
            border_image: None,
            border_slice: [0.0; 4],
            border_stretch: false,
            opacity: 1.0,
            is_light: false,
            z_index: 0,
            scrollbar: None,
            ellipsis: false,
            selection: Color::TRANSPARENT,
            prompt: Color::TRANSPARENT,
            always_scrolls: false,
            scroll_padding: 0.0,
            cursor: Cursor::Arrow,
            sounds: Sounds::default(),
        }
    }
}
