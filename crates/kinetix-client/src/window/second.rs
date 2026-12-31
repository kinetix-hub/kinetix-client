// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The window with only the map, to see it on another monitor.

use std::sync::Arc;

use anyhow::Result;
use kinetix_render::Rect;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use super::{App, Pane};
use crate::map;
use crate::session::Session;

const SECOND_SIZE: PhysicalSize<u32> = PhysicalSize::new(800, 600);

impl App {
    pub(super) fn toggle_second(&mut self, events: &ActiveEventLoop) -> Result<()> {
        let Some(open) = &mut self.open else { return Ok(()) };
        if open.second.take().is_some() || self.map.is_none() {
            return Ok(());
        }
        let mut attributes = Window::default_attributes().with_title("Kinetix - map").with_inner_size(SECOND_SIZE);
        // On another monitor when there is one.
        let current = open.main.window.current_monitor();
        if let Some(other) = events.available_monitors().find(|monitor| Some(monitor) != current.as_ref()) {
            let corner = other.position();
            attributes = attributes.with_position(PhysicalPosition::new(corner.x + 80, corner.y + 80));
        }
        let window = Arc::new(events.create_window(attributes)?);
        let size = window.inner_size();
        let screen = open.gpu.screen(None, window.clone(), size.width, size.height)?;
        open.second = Some(Pane { screen, window, hidden: false, place: Rect::default() });
        self.fit_second(size);
        Ok(())
    }

    pub(super) fn fit_second(&mut self, size: PhysicalSize<u32>) {
        let Some(open) = &mut self.open else { return };
        if let Some(second) = &mut open.second
            && second.resize(&open.gpu, size)
        {
            second.place = map::place(Rect::new(0.0, 0.0, size.width as f32, size.height as f32), false);
            second.redraw();
        }
    }

    pub(super) fn draw_second(&mut self) {
        let Some(open) = &mut self.open else { return };
        let Some(second) = open.second.as_ref().filter(|second| !second.hidden) else { return };
        let world = self.map.as_mut().map(|(map, _)| (&mut map.world, second.place));
        if !open.gpu.show(&second.screen, self.stage.bare_frame(world)) {
            second.redraw();
        }
        if let Some(tour) = &mut self.tour {
            tour.shown_second();
        }
    }

    /// What happens in the second window never reaches the interface, which is in the main one.
    pub(super) fn second_event(&mut self, events: &ActiveEventLoop, event: WindowEvent) {
        let Some(second) = self.open.as_mut().and_then(|open| open.second.as_mut()) else { return };
        match event {
            WindowEvent::CloseRequested => {
                if let Some(open) = &mut self.open {
                    open.second = None;
                }
            }
            WindowEvent::RedrawRequested => self.draw_second(),
            WindowEvent::Resized(size) => self.fit_second(size),
            WindowEvent::Occluded(hidden) => {
                second.hidden = hidden;
                second.redraw();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if !self.grips_key(events, &event) && !event.repeat {
                    self.key(event.physical_key, event.state);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::Focused(false) => {
                self.walking.clear();
                self.with_session(Session::release_all);
            }
            _ => {}
        }
    }
}
