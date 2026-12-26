//! Media widget lifecycle and presentation helpers

mod build;
mod card;
mod controller;
mod format;
mod layout;
mod parts;
mod selection;
mod shell;

pub(super) use self::controller::sync_playback_classes;
pub(in crate::ui) use self::controller::MediaWidget;
