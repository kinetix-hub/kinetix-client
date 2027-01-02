// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How the system shows the windows of the client: their title and their icon.

use kinetix_render::read_png;
use winit::window::{Icon, Window, WindowAttributes};

const ICON: &[u8] = include_bytes!("../../../../packaging/icon/kinetix.png");

pub(super) fn window(title: &str) -> WindowAttributes {
    Window::default_attributes().with_title(title).with_window_icon(icon())
}

fn icon() -> Option<Icon> {
    let (width, height, pixels) = read_png(ICON).ok()?;
    Icon::from_rgba(pixels, width, height).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn there_is_an_icon() {
        assert!(super::icon().is_some());
    }
}
