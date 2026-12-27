use gtk::prelude::*;
use unixnotis_core::{css::hooks, PanelConfig};

use super::{build_panel_search, SEARCH_REVEAL_TRANSITION_MS};

fn descendant_images(widget: &gtk::Widget, images: &mut Vec<gtk::Image>) {
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Ok(image) = current.clone().downcast::<gtk::Image>() {
            images.push(image);
        }
        descendant_images(&current, images);
        child = current.next_sibling();
    }
}

#[gtk::test]
fn search_widget_applies_visibility_copy_and_transition_policy() {
    let config = PanelConfig {
        search_visible: true,
        search_placeholder: "Find alerts".to_string(),
        search_magnifier_icon: "edit-find-symbolic".to_string(),
        ..PanelConfig::default()
    };

    let search = build_panel_search(&config);

    assert!(search.revealer.reveals_child());
    assert_eq!(
        search.revealer.transition_duration(),
        u32::try_from(SEARCH_REVEAL_TRANSITION_MS).expect("transition fits u32")
    );
    assert_eq!(
        search.entry.placeholder_text().as_deref(),
        Some("Find alerts")
    );
    assert!(search
        .magnifier
        .has_css_class(hooks::panel_shell::SEARCH_MAGNIFIER));
    assert_eq!(
        search.magnifier.icon_name().as_deref(),
        Some("edit-find-symbolic")
    );
    assert!(search
        .entry
        .has_css_class(hooks::panel_shell::SEARCH_OWNED_ICONS));
    assert!(!search.clear_button.get_visible());
}

#[gtk::test]
fn search_clear_action_tracks_and_removes_the_current_query() {
    let search = build_panel_search(&PanelConfig::default());

    search.entry.set_text("urgent");
    assert!(search.clear_button.get_visible());

    search.clear_button.emit_clicked();
    assert!(search.entry.text().is_empty());
    assert!(!search.clear_button.get_visible());
}

#[gtk::test]
fn search_entry_native_icons_are_suppressed_while_owned_magnifier_remains() {
    let search = build_panel_search(&PanelConfig {
        search_magnifier_icon: "edit-find-symbolic".to_string(),
        ..PanelConfig::default()
    });
    let display = gtk::gdk::Display::default().expect("GTK display");
    let provider = gtk::CssProvider::new();
    provider.load_from_string(unixnotis_core::INTERNAL_STRUCTURE_CSS);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    search.revealer.set_reveal_child(true);
    let window = gtk::Window::new();
    window.set_default_size(420, 80);
    window.set_child(Some(&search.revealer));
    window.present();
    let context = gtk::glib::MainContext::default();
    while context.pending() {
        context.iteration(false);
    }
    assert!(search.entry.is_mapped(), "search entry should be mapped");

    let mut native_images = Vec::new();
    descendant_images(search.entry.upcast_ref(), &mut native_images);
    assert!(
        !native_images.is_empty(),
        "GTK should expose native search-entry image children"
    );
    for image in native_images {
        let (_, natural_width, _, _) = image.measure(gtk::Orientation::Horizontal, -1);
        let (_, natural_height, _, _) = image.measure(gtk::Orientation::Vertical, -1);
        assert!(
            natural_width <= 1,
            "native search icon must reserve at most one pixel of width"
        );
        assert!(
            natural_height <= 1,
            "native search icon must reserve at most one pixel of height"
        );
    }

    assert!(search
        .magnifier
        .has_css_class(hooks::panel_shell::SEARCH_MAGNIFIER));
    let (_, owned_width, _, _) = search.magnifier.measure(gtk::Orientation::Horizontal, -1);
    let (_, owned_height, _, _) = search.magnifier.measure(gtk::Orientation::Vertical, -1);
    assert!(owned_width > 0, "owned magnifier must keep a visible width");
    assert!(
        owned_height > 0,
        "owned magnifier must keep a visible height"
    );
    assert_eq!(
        search.magnifier.icon_name().as_deref(),
        Some("edit-find-symbolic")
    );

    gtk::style_context_remove_provider_for_display(&display, &provider);
    window.close();
}
