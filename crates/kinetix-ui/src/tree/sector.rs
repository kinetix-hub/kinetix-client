// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! An element that is only a part of a ring around its middle, as the slices of a wheel: there it has its color and its
//! border, and only there it answers to the pointer.

use kinetix_render::{Point, Sector};

use super::Interface;
use super::paint::Canvas;
use crate::value::Value;

/// The inner and the outer radius, and where it begins and ends in degrees, from the right side to below.
pub(super) fn read_sector(value: &Value) -> Option<Sector> {
    let text = value.to_string();
    let mut numbers = text.split_whitespace().map(|number| number.parse::<f32>().ok().filter(|it| it.is_finite()));
    let sector =
        Sector { inner: numbers.next()??, outer: numbers.next()??, from: numbers.next()??, to: numbers.next()?? };
    numbers.next().is_none().then_some(sector)
}

impl Interface {
    /// Every element that is not one of these has all of its place.
    pub(super) fn is_in_sector(&self, node: usize, at: Point) -> bool {
        let own = &self.nodes[node];
        let middle = Point { x: own.rect.x + own.rect.width / 2.0, y: own.rect.y + own.rect.height / 2.0 };
        let at = Point { x: at.x - middle.x, y: at.y - middle.y };
        !own.shaped || own.sector.is_some_and(|sector| sector.contains(at))
    }

    pub(super) fn paint_sector(&self, canvas: &mut Canvas<'_>, node: usize, opacity: f32) {
        let own = &self.nodes[node];
        let Some(sector) = own.sector.map(|sector| sector.scaled(self.scale)) else { return };
        let middle = Point {
            x: (own.rect.x + own.rect.width / 2.0) * self.scale,
            y: (own.rect.y + own.rect.height / 2.0) * self.scale,
        };
        let style = &own.style;
        canvas.list.sector(middle, sector, None, style.background.faded(opacity), style.is_light);
        if let Ok(layout) = self.placer.layout(own.place)
            && layout.border.top > 0.0
        {
            let line = (layout.border.top * self.scale).round().max(1.0);
            canvas.list.sector(middle, sector, Some(line), style.border_color.faded(opacity), false);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use kinetix_render::{DrawList, Fonts, Images};

    use super::super::thing::NoThings;
    use super::*;
    use crate::markup::{self, Document};
    use crate::{Library, Store};

    /// A quarter of a ring below and to the right, in a place of 100 by 100 pixels.
    fn opened(sector: &str) -> Interface {
        let window =
            r#"<box id="wheel" dock="center"><box class="slice" sector="{slice}" set="{data}" to="pressed"/></box>"#;
        let css = ".slice { width: 100px; height: 100px; background-color: #ff000080; border-width: 2px; \
                   border-color: white; mix-blend-mode: plus-lighter; }";
        let (mut library, mut errors) = (Library::default(), Vec::new());
        library.sheet.add(&"wheel.css".into(), css, None, &mut errors);
        let Ok(Document::Window(element)) = markup::parse(&"wheel.ui".into(), window) else { panic!() };
        library.windows.insert("wheel".into(), element);
        library.sheet.finish(&mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let store = Rc::new(RefCell::new(Store::default()));
        store.borrow_mut().set("slice", sector.into());
        let mut interface = Interface::new(Arc::new(library), store, "en");
        interface.set_view(300.0, 300.0, 1.0);
        interface.open("wheel").unwrap();
        interface.update(&mut Fonts::load(&[]));
        interface
    }

    fn is_pointed(interface: &mut Interface, x: f32, y: f32) -> bool {
        let area = interface.area("#wheel .slice").unwrap();
        interface.pointer_moved(area.x + x, area.y + y);
        interface.is_pointed("#wheel .slice")
    }

    #[test]
    fn only_its_part_of_the_ring_answers_to_the_pointer() {
        let mut interface = opened("20 40 0 90");
        assert!(is_pointed(&mut interface, 75.0, 70.0));
        assert!(!is_pointed(&mut interface, 55.0, 55.0), "inside the ring");
        assert!(!is_pointed(&mut interface, 98.0, 98.0), "out of it");
        assert!(!is_pointed(&mut interface, 25.0, 30.0), "the other side");
    }

    #[test]
    fn it_has_a_piece_for_its_color_and_another_for_its_border() {
        let painted = |sector| {
            let (mut fonts, mut images, mut list) = (Fonts::load(&[]), Images::new("images"), DrawList::default());
            opened(sector).paint(&mut list, &mut images, &mut fonts, &mut NoThings);
            list.len()
        };
        assert_eq!(painted("20 40 0 90"), 2);
        for not_one in ["", "20 40 0", "20 40 0 90 1", "a b c d", "0 inf 0 90", "40 20 0 90"] {
            assert_eq!(painted(not_one), 0, "'{not_one}'");
        }
    }

    #[test]
    fn without_a_sector_nothing_answers() {
        assert!(!is_pointed(&mut opened("nothing"), 75.0, 70.0));
    }
}
