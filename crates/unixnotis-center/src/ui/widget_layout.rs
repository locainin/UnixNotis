//! Place existing controls in independent rows without recreating their state

use gtk::prelude::*;
use unixnotis_core::{hooks::panel_shell, PanelWidgetSection, WidgetCell, WidgetTarget};

use super::widgets::{cards::CardGrid, stats::StatGrid, toggles::ToggleGrid};
use super::UiState;

#[derive(Default)]
pub(super) struct WidgetLayout {
    rows: Vec<gtk::Grid>,
    moved: Vec<(WidgetTarget, gtk::Widget)>,
}

impl WidgetLayout {
    pub(super) const fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

impl UiState {
    pub(super) fn apply_widget_order(&self, order: &[PanelWidgetSection]) {
        let sections = &self.panel.sections;
        let mut previous: Option<&gtk::Widget> =
            self.widget_layout.rows.last().map(gtk::Grid::upcast_ref);
        for &section in order {
            let child = sections.section(section);
            // Explicit sections are already attached to a custom row
            if child.parent().as_ref() == Some(sections.widget_stack.upcast_ref()) {
                sections.widget_stack.reorder_child_after(child, previous);
                previous = Some(child.upcast_ref());
            }
        }
    }

    pub(super) fn restore_widget_layout(&mut self) {
        let sections = &self.panel.sections;
        let layout = std::mem::take(&mut self.widget_layout);
        for (target, child) in layout.moved {
            if let Some(grid) = child.parent().and_downcast::<gtk::Grid>() {
                grid.remove(&child);
            }
            match target {
                WidgetTarget::Section(_) => sections.widget_stack.append(&child),
                WidgetTarget::Volume => sections.quick_controls.prepend(&child),
                WidgetTarget::Brightness => sections.quick_controls.append(&child),
                _ => {
                    if let Some(slot) = self.grid_slot(target) {
                        slot.set_child(Some(&child));
                        slot.set_visible(true);
                    }
                }
            }
        }
        for row in layout.rows {
            sections.widget_stack.remove(&row);
        }
        self.sync_remaining_sections();
        self.apply_widget_order(&self.config.panel.widget_order);
    }

    pub(super) fn mount_widget_layout(&mut self) {
        let mut layout = WidgetLayout::default();
        let stack = &self.panel.sections.widget_stack;
        for cells in &self.config.widgets.rows {
            let (row, _) = self.build_layout_row(cells, &mut layout);
            stack.insert_child_after(&row, layout.rows.last());
            layout.rows.push(row);
        }
        self.sync_remaining_sections();
        self.widget_layout = layout;
    }

    fn sync_remaining_sections(&self) {
        let sections = &self.panel.sections;
        sections
            .quick_controls
            .set_visible(sections.quick_controls.first_child().is_some());
        for (section, grid) in [
            (
                &sections.toggle_container,
                self.toggles.as_ref().map(ToggleGrid::root),
            ),
            (
                &sections.stat_container,
                self.stats.as_ref().map(StatGrid::root),
            ),
            (
                &sections.card_container,
                self.cards.as_ref().map(CardGrid::root),
            ),
        ] {
            // Keep the heading only when a control remains in its original grid
            section.set_visible(grid.is_some_and(|g| {
                std::iter::successors(g.first_child(), WidgetExt::next_sibling)
                    .any(|c| c.get_visible())
            }));
        }
    }

    fn grid_slot(&self, target: WidgetTarget) -> Option<gtk::FlowBoxChild> {
        match target {
            WidgetTarget::Stat(i) => self.stats.as_ref()?.root().child_at_index(i),
            WidgetTarget::Toggle(i) => self.toggles.as_ref()?.root().child_at_index(i),
            WidgetTarget::Card(i) => self.cards.as_ref()?.root().child_at_index(i),
            _ => None,
        }
    }

    fn take_widget(&self, target: WidgetTarget) -> Option<gtk::Widget> {
        let sections = &self.panel.sections;
        match target {
            WidgetTarget::Section(section) => {
                let child = sections.section(section);
                sections.widget_stack.remove(child);
                Some(child.clone().upcast())
            }
            WidgetTarget::Volume | WidgetTarget::Brightness => {
                let slider = if target == WidgetTarget::Volume {
                    self.volume.as_ref()?
                } else {
                    self.brightness.as_ref()?
                };
                sections.quick_controls.remove(&slider.root);
                Some(slider.root.clone().upcast())
            }
            _ => {
                // Keep the hidden wrapper so later positions do not shift on removal
                let slot = self.grid_slot(target)?;
                let child = slot.child()?;
                slot.set_child(None::<&gtk::Widget>);
                slot.set_visible(false);
                Some(child)
            }
        }
    }

    fn build_layout_row(
        &self,
        cells: &[WidgetCell],
        layout: &mut WidgetLayout,
    ) -> (gtk::Grid, bool) {
        let grid = gtk::Grid::new();
        grid.add_css_class(panel_shell::LAYOUT_ROW);
        grid.set_column_homogeneous(true);
        grid.set_column_spacing(self.config.widgets.grid_spacing);
        grid.set_hexpand(true);
        let mut column = 0;
        let mut fixed_content = false;
        for cell in cells {
            let span = i32::from(cell.span());
            let widget: gtk::Widget = match cell {
                WidgetCell::Group { group, rows, .. } => {
                    let stack = gtk::Box::new(
                        gtk::Orientation::Vertical,
                        self.panel.sections.widget_stack.spacing(),
                    );
                    stack.add_css_class(panel_shell::LAYOUT_GROUP);
                    stack.add_css_class(&format!("unixnotis-layout-{group}"));
                    let mut fixed = false;
                    for row in rows {
                        let (child, visible) = self.build_layout_row(row, layout);
                        fixed |= visible;
                        stack.append(&child);
                    }
                    self.collapse_empty_layout(stack.upcast_ref(), fixed);
                    fixed_content |= fixed;
                    stack.upcast()
                }
                WidgetCell::Name(name) | WidgetCell::Spanned { widget: name, .. } => {
                    let Some(target) = self.config.widgets.widget_target(name) else {
                        continue;
                    };
                    let Some(child) = self.take_widget(target) else {
                        continue;
                    };
                    fixed_content |= target != WidgetTarget::Section(PanelWidgetSection::Media)
                        && child.get_visible();
                    layout.moved.push((target, child.clone()));
                    child
                }
            };
            grid.attach(&widget, column, 0, span, 1);
            column += span;
        }
        self.collapse_empty_layout(grid.upcast_ref(), fixed_content);
        (grid, fixed_content)
    }

    fn collapse_empty_layout(&self, container: &gtk::Widget, fixed_content: bool) {
        if !fixed_content {
            // Only media can appear and disappear between structural layout changes
            let media = &self.panel.sections.media_container;
            if media.is_ancestor(container) {
                media
                    .bind_property("visible", container, "visible")
                    .sync_create()
                    .build();
            } else {
                container.set_visible(false);
            }
        }
    }
}
