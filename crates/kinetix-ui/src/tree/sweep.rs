// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Choosing by passing over many small elements with the button of the mouse down, as in a table of colors.

use kinetix_render::Point;

use super::Interface;
use super::input::Drag;
use crate::style::State;

impl Interface {
    /// Does what the element under the pointer does, if it is one of those and not the last one. Between two of them
    /// nothing changes.
    pub(super) fn sweep(&mut self, at: Point, last: Option<usize>) {
        let found = self.hit(at).and_then(|hit| self.nodes.above(hit).find(|&node| self.nodes[node].sweeps));
        let is_off = |node: usize| self.nodes.above(node).any(|above| self.nodes[above].state.has(State::DISABLED));
        let Some(node) = found.filter(|&node| last != Some(node) && !is_off(node)) else { return };
        self.pointer.drag = Some(Drag::Sweep { node });
        let mut has_changed = false;
        for action in self.nodes[node].actions.clone() {
            has_changed |= self.act(&action);
        }
        if has_changed {
            self.emit("change", node);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use kinetix_render::Fonts;

    use super::*;
    use crate::markup::{self, Document};
    use crate::{Library, Store};

    #[test]
    fn what_the_pointer_passes_over_with_the_button_down_is_chosen() {
        let window = r#"<row id="colors" dock="center">
            <box class="one" sweeps="" set="{color}" to="1"/><box class="two" sweeps="" set="{color}" to="2"/>
            <box class="off" sweeps="" set="{color}" to="3" disabled="{true}"/>
        </row>"#;
        let (mut library, mut errors) = (Library::default(), Vec::new());
        library.sheet.add(&"colors.css".into(), "box { width: 10px; height: 10px; }", None, &mut errors);
        let Ok(Document::Window(element)) = markup::parse(&"colors.ui".into(), window) else { panic!() };
        library.windows.insert("colors".into(), element);
        library.sheet.finish(&mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let store = Rc::new(RefCell::new(Store::default()));
        let mut interface = Interface::new(Arc::new(library), store.clone(), "en");
        interface.set_view(400.0, 400.0, 1.0);
        interface.open("colors").unwrap();
        interface.update(&mut Fonts::load(&[]));
        let color = || store.borrow().get("color").map(ToString::to_string).unwrap_or_default();
        let area = interface.area(".one").unwrap();
        interface.pointer_moved(area.x + 5.0, area.y + 5.0);
        assert_eq!(color(), "", "the button is up");
        interface.pointer_pressed();
        assert_eq!(color(), "1", "when it goes down, not when it goes up");
        interface.pointer_moved(area.x + 15.0, area.y + 5.0);
        assert_eq!(color(), "2");
        interface.pointer_moved(area.x + 25.0, area.y + 5.0);
        interface.pointer_released();
        assert_eq!(color(), "2");
        interface.pointer_moved(area.x + 5.0, area.y + 5.0);
        assert_eq!(color(), "2");
    }
}
