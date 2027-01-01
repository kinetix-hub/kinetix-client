// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Draws rectangles, images and text on the graphics card. Knows nothing about the game or the interface.

mod atlas;
mod draw_list;
mod error;
mod geometry;
mod gpu;
mod images;
mod letter;
mod pictures;
mod sprites;
mod text;
mod world;

pub use draw_list::{DrawList, ImageQuad};
pub use error::RenderError;
pub use geometry::{Color, Point, Rect, Sector, Size};
pub use gpu::{Frame, Gpu, Screen, Snapshot};
pub use images::{ImageId, Images, read_image, read_png};
pub use sprites::{SpritePlace, Sprites};
pub use text::{Colored, Fonts, Marks, TextBlock, TextStyle};
pub use world::{LightMap, PALETTE, Paint, Smoothing, World};
