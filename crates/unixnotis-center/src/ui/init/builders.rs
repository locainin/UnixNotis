//! Startup widget builders

use std::rc::Rc;

use gtk::prelude::*;

use super::super::{icons, media, notifications, panel, UiStateInit};

pub(super) fn build_notification_list(
    panel: &panel::widgets::PanelWidgets,
    init: &UiStateInit,
    icon_resolver: Rc<icons::IconResolver>,
) -> notifications::NotificationList {
    // Notification list owns row virtualization and icon resolution
    // Startup only passes the resolved policy and shared channels
    notifications::NotificationList::new(
        panel.sections.scroller.clone(),
        init.command_tx.clone(),
        init.event_tx.clone(),
        icon_resolver,
        (&init.config).into(),
    )
}

pub(super) fn build_media_widget(
    panel: &panel::widgets::PanelWidgets,
    init: &UiStateInit,
) -> Option<media::MediaWidget> {
    let panel_width = panel::geometry::requested_panel_width(&panel.root);
    let media = init.media_handle.as_ref().map(|handle| {
        let media = media::MediaWidget::new(
            &panel.sections.media_container,
            handle.clone(),
            panel_width,
            &init.config.media,
        );
        media.set_reduced_motion(init.config.panel.reduced_motion);
        media
    });

    if media.is_none() {
        // Hidden container keeps layout stable without reserving blank media space
        panel.sections.media_container.set_visible(false);
    }
    media
}

pub(super) fn icon_resolver_for_widgets(
    config_path: &std::path::Path,
) -> unixnotis_core::IconAssetResolver {
    match unixnotis_core::Config::config_dir_for_path(config_path) {
        Ok(config_dir) => unixnotis_core::IconAssetResolver::new(config_dir),
        Err(err) => {
            // An unknown root disables file assets instead of consulting the process directory
            tracing::warn!(
                ?err,
                "widget icon assets disabled because config dir is unavailable"
            );
            unixnotis_core::IconAssetResolver::disabled()
        }
    }
}
