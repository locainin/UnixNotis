//! Shared GTK layout for fixed-column widget grids

use gtk::prelude::*;

pub(super) fn build_grid<'a, W: IsA<gtk::Widget> + 'a>(
    class: &str,
    columns: usize,
    spacing: u32,
    items: impl ExactSizeIterator<Item = &'a W>,
) -> Option<gtk::FlowBox> {
    if items.len() == 0 {
        return None;
    }
    let root = gtk::FlowBox::new();
    root.add_css_class(class);
    root.set_selection_mode(gtk::SelectionMode::None);
    apply_grid_layout(&root, columns, spacing);
    root.set_halign(gtk::Align::Fill);
    root.set_hexpand(true);
    for item in items {
        root.insert(item, -1);
    }
    Some(root)
}

pub(in crate::ui) fn apply_grid_layout(root: &gtk::FlowBox, columns: usize, spacing: u32) {
    let columns = flowbox_columns(columns);
    // Adjust the outer limit first so a live increase or decrease keeps min <= max
    if columns < root.min_children_per_line() {
        root.set_min_children_per_line(columns);
        root.set_max_children_per_line(columns);
    } else {
        root.set_max_children_per_line(columns);
        root.set_min_children_per_line(columns);
    }
    root.set_row_spacing(spacing);
    root.set_column_spacing(spacing);
}

fn flowbox_columns(columns: usize) -> u32 {
    u32::try_from(columns.max(1)).unwrap_or(u32::MAX)
}

#[cfg(test)]
#[path = "tests/grid.rs"]
mod tests;
