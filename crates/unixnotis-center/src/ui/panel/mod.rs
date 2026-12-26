//! Panel layout and widget construction for the center window
//!
//! The folder root contains module wiring only

pub(in crate::ui) mod apply;
pub(in crate::ui) mod behavior;
pub(in crate::ui) mod body;
pub(in crate::ui) mod build;
pub(in crate::ui) mod geometry;
pub(in crate::ui) mod header;
pub(in crate::ui) mod motion;
pub(in crate::ui) mod notice;
mod state;
pub(in crate::ui) mod widgets;

pub(in crate::ui) use state::set_class_state;
