//! Follow the popup surface's input bounds without repainting unchanged regions

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gdk4_wayland::prelude::WaylandSurfaceExt;
use gtk::cairo;
use gtk::prelude::*;

#[derive(Clone)]
pub(in super::super) struct PopupInputRegionState(Rc<RegionState>);

struct RegionState {
    allow_click_through: Cell<bool>,
    last: Cell<Option<Bounds>>,
    retry: RefCell<Option<gtk::TickCallbackId>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bounds {
    Empty,
    Surface(i32, i32),
}

impl PopupInputRegionState {
    pub(super) fn new(allow_click_through: bool) -> Self {
        Self(Rc::new(RegionState {
            allow_click_through: Cell::new(allow_click_through),
            last: Cell::new(None),
            retry: RefCell::new(None),
        }))
    }

    pub(super) fn set_allow_click_through(&self, allow: bool) {
        self.0.allow_click_through.set(allow);
    }

    pub(super) fn reset_runtime_state(&self) {
        // A remap can replace the underlying surface even at the same size
        self.0.last.set(None);
        if let Some(callback) = self.0.retry.take() {
            callback.remove();
        }
    }

    fn bounds(&self, width: i32, height: i32, visible: bool) -> Option<Bounds> {
        if !visible || self.0.allow_click_through.get() {
            Some(Bounds::Empty)
        } else if width > 0 && height > 0 {
            Some(Bounds::Surface(width, height))
        } else {
            // An interactive stack needs a real allocation before it can accept clicks
            None
        }
    }

    fn changed_region(&self, bounds: Bounds) -> Option<cairo::Region> {
        // Map, layout and reveal signals can all report the same allocation
        if self.0.last.replace(Some(bounds)) == Some(bounds) {
            return None;
        }
        Some(match bounds {
            Bounds::Empty => cairo::Region::create(),
            Bounds::Surface(w, h) => {
                cairo::Region::create_rectangle(&cairo::RectangleInt::new(0, 0, w, h))
            }
        })
    }
}

pub(in super::super) fn refresh_popup_input_region(
    window: &gtk::ApplicationWindow,
    stack: &gtk::Box,
    input_region: &PopupInputRegionState,
) {
    if !apply_region(window, stack, input_region) || !window.is_mapped() {
        return;
    }
    // Only a mapped, interactive stack awaiting its first allocation needs a tick
    if input_region.0.retry.borrow().is_some() {
        return;
    }
    let stack = stack.clone();
    let state = input_region.clone();
    let callback = window.add_tick_callback(move |window, _| {
        if apply_region(window, &stack, &state) {
            gtk::glib::ControlFlow::Continue
        } else {
            state.0.retry.take();
            gtk::glib::ControlFlow::Break
        }
    });
    input_region.0.retry.replace(Some(callback));
}

fn apply_region(
    window: &gtk::ApplicationWindow,
    stack: &gtk::Box,
    input_region: &PopupInputRegionState,
) -> bool {
    let Some(surface) = window.surface() else {
        // Realize and map both apply the region once a surface is available
        return false;
    };
    let width = surface.width();
    let height = surface.height();
    let Some(bounds) = input_region.bounds(width, height, popup_stack_has_visible_widgets(stack))
    else {
        return true;
    };
    if let Some(region) = input_region.changed_region(bounds) {
        surface.set_input_region(&region);
        force_wayland_commit_if_available(&surface);
        surface.queue_render();
    }
    false
}

fn force_wayland_commit_if_available(surface: &gtk::gdk::Surface) {
    // Wayland keeps surface state double-buffered until commit
    // For the first popup that can leave the new input region pending until some later change
    if let Ok(surface) = surface.clone().downcast::<gdk4_wayland::WaylandSurface>() {
        surface.force_next_commit();
    }
}

fn popup_stack_has_visible_widgets(stack: &gtk::Box) -> bool {
    let mut child = stack.first_child();
    while let Some(widget) = child {
        if widget.get_visible() {
            return true;
        }
        child = widget.next_sibling();
    }
    false
}

#[cfg(test)]
#[path = "tests/input_region.rs"]
mod tests;
