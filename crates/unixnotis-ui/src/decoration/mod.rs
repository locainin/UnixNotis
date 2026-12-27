//! CSS-owned decorative space shared by panel and popup notification cards

mod widget;

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;

pub use widget::NotificationDecoration;
