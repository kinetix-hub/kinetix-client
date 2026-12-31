// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! `plot`: a line that goes through numbers from 0 to 1, spread from the left side to the right one.

use kinetix_render::Rect;

use super::Interface;
use super::paint::Canvas;
use crate::value::Value;

/// How thick it is, in interface pixels, as in the official `TibiaGraph.qml`.
const THICK: f32 = 2.0;
/// More would be closer to each other than the pixels are.
const MOST_NUMBERS: usize = 500;

impl Interface {
    /// Without softened edges, as the official one: a piece for each column of pixels.
    pub(super) fn paint_plot(&mut self, canvas: &mut Canvas<'_>, node: usize, target: Rect, opacity: f32) {
        let own = &self.nodes[node];
        let Some(path) = &own.plot else { return };
        let color = own.style.text.color.faded(opacity);
        let thick = (THICK * self.scale).round().max(1.0).min(target.height);
        let store = self.store.borrow();
        let Some(Value::List(list)) = store.get(path) else { return };
        let number = |value: &Value| value.number().filter(|number| number.is_finite()).unwrap_or(0.0);
        let numbers: Vec<_> =
            list.iter().take(MOST_NUMBERS).map(|value| number(value).clamp(0.0, 1.0) as f32).collect();
        let columns = target.width as usize;
        let Some(last) = numbers.len().checked_sub(1).filter(|&last| last > 0 && columns > 0) else { return };
        let height = |x: usize| {
            let along = x as f32 / columns as f32 * last as f32;
            let before = numbers.get(along as usize).copied().unwrap_or_default();
            let after = numbers.get(along as usize + 1).copied().unwrap_or(before);
            let number = before + (after - before) * along.fract();
            (target.y + (target.height - thick) * (1.0 - number)).round()
        };
        let mut start = height(0);
        for x in 0..columns {
            let end = height(x + 1);
            let (top, bottom) = (start.min(end), start.max(end));
            canvas.list.solid(Rect::new(target.x + x as f32, top, 1.0, bottom - top + thick), color);
            start = end;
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

    /// How many pieces are painted for these numbers, in a place of 20 by 10 pixels.
    fn painted(numbers: Vec<Value>) -> usize {
        let window = r#"<row id="line" dock="center"><plot of="{line}"/></row>"#;
        let (mut library, mut errors) = (Library::default(), Vec::new());
        library.sheet.add(&"line.css".into(), "plot { width: 20px; height: 10px; }", None, &mut errors);
        let Ok(Document::Window(element)) = markup::parse(&"line.ui".into(), window) else { panic!() };
        library.windows.insert("line".into(), element);
        library.sheet.finish(&mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let store = Rc::new(RefCell::new(Store::default()));
        store.borrow_mut().set("line", Value::List(numbers));
        let mut interface = Interface::new(Arc::new(library), store, "en");
        interface.set_view(100.0, 100.0, 1.0);
        interface.open("line").unwrap();
        let (mut fonts, mut images, mut list) = (Fonts::load(&[]), Images::new("images"), DrawList::default());
        interface.update(&mut fonts);
        interface.paint(&mut list, &mut images, &mut fonts, &mut NoThings);
        list.len()
    }

    #[test]
    fn it_has_a_piece_for_each_column_and_accepts_any_data() {
        assert_eq!(painted(vec![0.0.into(), 1.0.into(), 0.5.into()]), 20);
        assert_eq!(painted(vec![]), 0);
        assert_eq!(painted(vec![1.0.into()]), 0);
        assert_eq!(painted(vec![f64::NAN.into(), "text".into(), Value::Nil, (-9.0).into(), 1e300.into()]), 20);
        assert_eq!(painted(vec![0.5.into(); 5000]), 20);
    }
}
