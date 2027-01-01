// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! `item`: a thing of the game on the screen. Only the client knows how it looks and what can be done with it; here is
//! where it is and which one the pointer is over.

use kinetix_render::{Color, ImageId, ImageQuad, Images, Point, Rect};

use super::Interface;
use super::paint::Canvas;
use crate::style::State;
use crate::value::Value;

/// From this size on, someone is as large as on the map, in the middle. In a place twice as large, everything is twice as
/// large.
const WHOLE: f32 = 64.0;

/// How the things of the game look.
pub trait Things {
    /// The picture of a thing now. `None` when there is none, or not yet.
    fn picture(&mut self, images: &mut Images, id: u16, amount: u16) -> Option<ImageId>;

    /// The same for someone, still and seen from the front.
    fn creature(&mut self, images: &mut Images, look: Look) -> Option<ImageId>;

    /// The mark of what a thing is worth. `None` when it is worth nothing, or the player does not want to see it.
    fn worth(&self, _: u16) -> Option<Worth> {
        None
    }

    /// A picture that does not come with the game, by its name.
    fn remote(&mut self, _: &mut Images, _: &str) -> Option<ImageId> {
        None
    }
}

/// What says how much a thing is worth: an image of the interface, as large as the thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Worth {
    pub image: &'static str,
    /// Over the thing, and not behind it.
    pub is_over: bool,
}

/// Where the pointer is in a `picture`, in interface pixels from its corner.
#[derive(Debug, Clone, PartialEq)]
pub struct Pointed {
    pub name: String,
    pub at: Point,
}

/// How someone looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Look {
    pub outfit: u16,
    /// Head, body, legs and feet.
    pub colors: [u8; 4],
    /// One bit for each of the two.
    pub addons: u8,
    /// Which part of someone who is seen in four pictures, line by line, where there is room for all of it.
    pub quarter: Option<u8>,
}

/// Where there is no game.
pub struct NoThings;

impl Things for NoThings {
    fn picture(&mut self, _: &mut Images, _: u16, _: u16) -> Option<ImageId> {
        None
    }

    fn creature(&mut self, _: &mut Images, _: Look) -> Option<ImageId> {
        None
    }
}

impl Interface {
    /// The thing in the middle of its element, as large as it fits.
    pub(super) fn paint_thing(&mut self, canvas: &mut Canvas<'_>, node: usize, opacity: f32) {
        if let Some(name) = &self.nodes[node].drawn {
            let (place, zoom) = (self.nodes[node].rect, self.nodes[node].zoom);
            match canvas.images.drawing(name) {
                Some(image) if zoom > 1.0 => {
                    self.paint_zoomed(canvas, place, image, Color::WHITE.faded(opacity), zoom);
                }
                Some(image) => self.paint_image(canvas, place, image, opacity),
                None => {}
            }
            return;
        }
        let Some(path) = &self.nodes[node].thing else { return };
        let place = self.nodes[node].rect;
        // What a list does not show would take the place of what is seen.
        let clip = self.nodes[node].clip;
        let is_seen = place.x < clip.x + clip.width
            && clip.x < place.x + place.width
            && place.y < clip.y + clip.height
            && clip.y < place.y + place.height;
        if !is_seen {
            return;
        }
        let most = (place.width / WHOLE).max(1.0);
        let name = match self.store.borrow().get(&format!("{path}.picture")) {
            Some(Value::Text(name)) => Some(name.clone()),
            _ => None,
        };
        if let Some(name) = name {
            if let Some(image) = canvas.things.remote(canvas.images, &name) {
                self.paint_zoomed(canvas, place, image, Color::WHITE.faded(opacity), most.min(2.0));
            }
            return;
        }
        let number = |name: &str| {
            let store = self.store.borrow();
            let number = store.get(&format!("{path}.{name}")).and_then(Value::number)?;
            (0.0..=f64::from(u16::MAX)).contains(&number).then_some(number as u16)
        };
        // Only the shape of someone who is not known.
        let is_shadow = matches!(self.store.borrow().get(&format!("{path}.is-shadow")), Some(Value::Bool(true)));
        let tint = if is_shadow { Color::BLACK } else { Color::WHITE }.faded(opacity);
        let small = |name: &str| number(name).and_then(|number| u8::try_from(number).ok()).unwrap_or(0);
        let image = if let Some(outfit) = number("outfit").filter(|&outfit| outfit > 0) {
            let colors = ["colors.0", "colors.1", "colors.2", "colors.3"].map(small);
            let look = Look { outfit, colors, addons: small("addons"), quarter: None };
            if place.width >= WHOLE {
                for quarter in 0..4 {
                    let look = Look { quarter: Some(quarter), ..look };
                    if let Some(image) = canvas.things.creature(canvas.images, look) {
                        let (width, height) = (place.width / 2.0, place.height / 2.0);
                        let (x, y) = (f32::from(quarter % 2) * width, f32::from(quarter / 2) * height);
                        let quarter = Rect::new(place.x + x, place.y + y, width, height);
                        self.paint_zoomed(canvas, quarter, image, tint, most);
                    }
                }
                return;
            }
            canvas.things.creature(canvas.images, look)
        } else {
            let Some(id) = number("id").filter(|&id| id > 0) else { return };
            let worth = self.nodes[node].is_valued.then(|| canvas.things.worth(id)).flatten();
            let mark = worth.and_then(|worth| Some((canvas.images.load(worth.image).ok()?, worth.is_over)));
            let picture = canvas.things.picture(canvas.images, id, number("amount").unwrap_or(1));
            let below = mark.filter(|(_, is_over)| !is_over).map(|(image, _)| image);
            let above = mark.filter(|(_, is_over)| *is_over).map(|(image, _)| image);
            let most = most.max(self.nodes[node].zoom);
            for image in below.into_iter().chain(picture).chain(above) {
                self.paint_zoomed(canvas, place, image, tint, most);
            }
            if let Some((image, color)) = picture.zip(self.cover(path)) {
                self.paint_as(canvas, place, image, color.faded(opacity), most, true);
            }
            return;
        };
        if let Some(image) = image {
            self.paint_zoomed(canvas, place, image, tint, most);
        }
    }

    fn paint_image(&self, canvas: &mut Canvas<'_>, own: Rect, image: ImageId, opacity: f32) {
        self.paint_zoomed(canvas, own, image, Color::WHITE.faded(opacity), 1.0);
    }

    /// The color that is over a thing, as strong as it is now.
    fn cover(&self, path: &str) -> Option<Color> {
        let store = self.store.borrow();
        let Value::Text(color) = store.get(&format!("{path}.cover"))? else { return None };
        let covered = store.get(&format!("{path}.covered")).and_then(Value::number).unwrap_or(1.0);
        Some(Color::read(color)?.faded(covered as f32))
    }

    fn paint_zoomed(&self, canvas: &mut Canvas<'_>, own: Rect, image: ImageId, tint: Color, most: f32) {
        self.paint_as(canvas, own, image, tint, most, false);
    }

    fn paint_as(&self, canvas: &mut Canvas<'_>, own: Rect, image: ImageId, tint: Color, most: f32, is_shape: bool) {
        let (width, height) = canvas.images.size(image);
        let (width, height) = (width as f32, height as f32);
        let zoom = (own.width / width.max(1.0)).min(own.height / height.max(1.0)).min(most);
        let (wide, tall) = (width * zoom, height * zoom);
        let target = Rect::new(own.x + (own.width - wide) / 2.0, own.y + (own.height - tall) / 2.0, wide, tall);
        let quad = ImageQuad {
            image,
            source: Rect::new(0.0, 0.0, width, height),
            target: target.to_pixels(self.scale),
            scale: self.scale * zoom,
            shift: Point::default(),
            is_stretched: false,
            is_shape,
            is_grey: false,
            is_light: false,
            tint,
        };
        canvas.list.image(canvas.images, quad);
    }

    /// Where in the data is the thing under the pointer, even if there is nothing there now. What is around an empty
    /// place comes before it.
    pub fn thing_under(&self) -> Option<&str> {
        self.node_of_thing().and_then(|node| self.nodes[node].thing.as_deref())
    }

    fn node_of_thing(&self) -> Option<usize> {
        let hover = self.pointer.hover?;
        let store = self.store.borrow();
        let is_empty = |node: usize| {
            let path = self.nodes[node].thing.as_deref();
            path.and_then(|path| store.get(path)).is_none_or(|thing| *thing == Value::Nil)
        };
        // An empty place inside of something, as in a container, is only a part of it.
        let mut places = self.nodes.above(hover).filter(|&node| self.nodes[node].thing.is_some());
        let first = places.next()?;
        let node = if is_empty(first) { places.last().unwrap_or(first) } else { first };
        let is_off = self.nodes.above(node).any(|node| self.nodes[node].state.has(State::DISABLED));
        (!is_off).then_some(node)
    }

    /// The picture under the pointer, also when it is over something inside it.
    pub fn picture_under(&self) -> Option<Pointed> {
        let hover = self.pointer.hover?;
        let node = self.nodes.above(hover).find(|&node| self.nodes[node].drawn.is_some())?;
        let is_off = self.nodes.above(node).any(|node| self.nodes[node].state.has(State::DISABLED));
        let (at, corner) = (self.last_place(), self.nodes[node].rect);
        let at = Point { x: at.x - corner.x, y: at.y - corner.y };
        self.nodes[node].drawn.clone().filter(|_| !is_off).map(|name| Pointed { name, at })
    }

    /// Whether nothing of the interface is under the pointer, only the game.
    pub fn is_over_game(&self) -> bool {
        self.pointer.is_over() && self.pointer.hover.is_none() && self.modal().is_none()
    }

    /// Whether there is a menu, or something else that a press outside closes.
    pub fn has_popup(&self) -> bool {
        self.windows().into_iter().any(|(_, node)| self.nodes[node].popup)
    }

    /// While the player carries a thing, the element that would receive it is marked.
    pub fn mark_receiver(&mut self, is_carrying: bool) {
        let receiver = self.node_of_thing().filter(|_| is_carrying);
        if receiver != self.receiver {
            for (node, on) in [(self.receiver, false), (receiver, true)] {
                if let Some(node) = node.filter(|&node| self.nodes[node].alive) {
                    self.set_state(node, State::RECEIVES, on);
                    let around = self.nodes.above(node).skip(1).filter(|&node| self.nodes[node].thing.is_some());
                    for node in around.collect::<Vec<_>>() {
                        self.set_state(node, State::RECEIVES_INSIDE, on);
                    }
                }
            }
            self.receiver = receiver;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use kinetix_render::{DrawList, Fonts};

    use super::*;
    use crate::markup::{self, Document};
    use crate::{Library, Store};

    /// Says what was asked for.
    #[derive(Default)]
    struct Asked(Vec<(u16, u16)>, Vec<Look>);

    impl Things for Asked {
        fn picture(&mut self, images: &mut Images, id: u16, amount: u16) -> Option<ImageId> {
            self.0.push((id, amount));
            images.picture(id.into()).or_else(|| images.keep_picture(id.into(), 32, 32, vec![255; 32 * 32 * 4]))
        }

        fn creature(&mut self, _: &mut Images, look: Look) -> Option<ImageId> {
            self.1.push(look);
            None
        }
    }

    #[test]
    fn a_picture_says_where_the_pointer_is_and_tells_the_wheel() {
        let window = r#"<row id="map" dock="center"><picture of="minimap"><box class="mark"/></picture></row>"#;
        let sheet = "#map { width: 80px; padding: 10px; } picture { width: 40px; height: 40px; } .mark { width: 9px; height: 9px; }";
        let (mut library, mut errors) = (Library::default(), Vec::new());
        library.sheet.add(&"map.css".into(), sheet, None, &mut errors);
        let Ok(Document::Window(element)) = markup::parse(&"map.ui".into(), window) else { panic!() };
        library.windows.insert("map".into(), element);
        library.sheet.finish(&mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let mut interface = Interface::new(Arc::new(library), Rc::new(RefCell::new(Store::default())), "en");
        interface.set_view(400.0, 400.0, 2.0);
        interface.open("map").unwrap();
        interface.update(&mut Fonts::load(&[]));
        let area = interface.area("picture").unwrap();
        for (x, y) in [(4.0, 6.0), (30.0, 30.0)] {
            interface.pointer_moved(area.x + 2.0 * x, area.y + 2.0 * y);
            let at = Point { x, y };
            assert_eq!(interface.picture_under(), Some(Pointed { name: "minimap".into(), at }));
        }
        interface.take_events();
        [1.0, 0.4, 0.4, -0.5, -0.5].into_iter().for_each(|steps| interface.wheel(steps));
        let turned: Vec<_> = interface.take_events().into_iter().map(|event| event.name).collect();
        assert_eq!(turned, ["wheel-up", "wheel-down"]);
        interface.pointer_moved(area.x - 5.0, area.y);
        assert_eq!(interface.picture_under(), None);
    }

    #[test]
    fn a_thing_is_shown_and_found_by_its_place_in_the_data() {
        let window = r#"<row id="bag" dock="center"><item class="one" of="{bag.0}"/><item of="{bag.1}"/></row>"#;
        let sheet = "#bag { width: 80px; } item { width: 40px; height: 40px; }";
        let (mut library, mut errors) = (Library::default(), Vec::new());
        library.sheet.add(&"bag.css".into(), sheet, None, &mut errors);
        let Ok(Document::Window(element)) = markup::parse(&"bag.ui".into(), window) else { panic!() };
        library.windows.insert("bag".into(), element);
        library.sheet.finish(&mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let store = Rc::new(RefCell::new(Store::default()));
        let coin = Value::map([("id", 3031_u32.into()), ("amount", 50_u32.into())]);
        store.borrow_mut().set("bag", Value::List(vec![coin, Value::Nil]));
        let mut interface = Interface::new(Arc::new(library), store.clone(), "en");
        interface.set_view(200.0, 200.0, 1.0);
        interface.open("bag").unwrap();
        let (mut fonts, mut images, mut list) = (Fonts::load(&[]), Images::new("images"), DrawList::default());
        interface.update(&mut fonts);
        let mut asked = Asked::default();
        interface.paint(&mut list, &mut images, &mut fonts, &mut asked);
        assert_eq!(asked.0, [(3031, 50)]);

        let area = interface.area(".one").unwrap();
        interface.pointer_moved(area.x + 5.0, area.y + 5.0);
        assert_eq!(interface.thing_under(), Some("bag.0"));
        interface.mark_receiver(true);
        assert!(interface.area("item.one:receives").is_some());
        // The empty one also receives.
        interface.pointer_moved(area.x + 45.0, area.y + 5.0);
        interface.mark_receiver(true);
        assert!(interface.thing_under() == Some("bag.1") && interface.area("item.one:receives").is_none());
        interface.mark_receiver(false);
        assert!(interface.area("item:receives").is_none());
        interface.pointer_moved(190.0, 190.0);
        assert!(interface.thing_under().is_none() && interface.is_over_game());

        // A change of the data is painted again.
        store.borrow_mut().set("bag.1.id", 7_u32.into());
        store.borrow_mut().set("bag.0.id", 99_999_u32.into());
        assert!(interface.update(&mut fonts));
        asked.0.clear();
        interface.paint(&mut list, &mut images, &mut fonts, &mut asked);
        assert_eq!(asked.0, [(7, 1)]);

        // Someone has colors in the place of an amount.
        let colors = Value::List([1_u32, 2, 3, 4].map(Value::from).into());
        store
            .borrow_mut()
            .set("bag.1", Value::map([("outfit", 128_u32.into()), ("colors", colors), ("addons", 3_u32.into())]));
        interface.update(&mut fonts);
        interface.paint(&mut list, &mut images, &mut fonts, &mut asked);
        assert_eq!(asked.1, [Look { outfit: 128, colors: [1, 2, 3, 4], addons: 3, quarter: None }]);
    }

    #[test]
    fn how_much_larger_a_thing_may_be_has_limits() {
        let zooms = ["", "zoom=\"2\"", "zoom=\"8\"", "zoom=\"9\"", "zoom=\"{bag}\""].map(|zoom| {
            let window = format!(r#"<row id="bag" dock="center"><item of="{{bag}}" {zoom}/></row>"#);
            let (mut library, mut errors) = (Library::default(), Vec::new());
            library.sheet.add(
                &"bag.css".into(),
                "#bag { width: 80px; } item { width: 64px; height: 64px; }",
                None,
                &mut errors,
            );
            let Ok(Document::Window(element)) = markup::parse(&"bag.ui".into(), &window) else { panic!() };
            library.windows.insert("bag".into(), element);
            library.sheet.finish(&mut errors);
            let store = Rc::new(RefCell::new(Store::default()));
            store.borrow_mut().set("bag", Value::map([("id", 3031_u32.into())]));
            let mut interface = Interface::new(Arc::new(library), store, "en");
            interface.set_view(200.0, 200.0, 1.0);
            interface.open("bag").ok()?;
            interface.update(&mut Fonts::load(&[]));
            let area = interface.area("item")?;
            interface.pointer_moved(area.x + 5.0, area.y + 5.0);
            interface.pointer.hover.map(|node| interface.nodes[node].zoom)
        });
        assert_eq!(zooms, [Some(1.0), Some(2.0), Some(8.0), None, None]);
    }
}
