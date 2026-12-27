//! CSS stack state and surface-specific construction

use std::cell::RefCell;
use std::rc::Rc;

use gtk::CssProvider;
use unixnotis_core::{ThemeConfig, ThemePaths};

use super::super::provider::CssProviderBackend;
use crate::css::reload::reload_callback;
use crate::css::subscription::CssWatch;
use crate::css::PendingReload;
use unixnotis_core::file_watch::start_config_watcher;

/// Identifies which UI surface is loading CSS
#[derive(Clone, Copy, Debug)]
pub enum CssKind {
    Panel,
    Popup,
}

/// CSS provider stack for `UnixNotis` windows
#[derive(Clone)]
pub struct CssManager {
    // The generic inner stack keeps provider order testable without a display
    pub(super) inner: CssManagerInner<CssProvider>,
    // Manager clones share the GTK providers and their single active subscription
    pub(super) subscription: Rc<RefCell<Option<CssWatch>>>,
}

impl CssManager {
    #[must_use]
    pub fn new_panel(theme_paths: ThemePaths, theme_config: ThemeConfig) -> Self {
        // Panel stacks own panel, widget, and media layers but never popup CSS
        Self {
            subscription: Rc::default(),
            inner: CssManagerInner::new_panel(theme_paths, theme_config),
        }
    }

    #[must_use]
    pub fn new_popup(theme_paths: ThemePaths, theme_config: ThemeConfig) -> Self {
        // Popup stacks stay isolated so panel-only selectors cannot affect popup sizing
        Self {
            subscription: Rc::default(),
            inner: CssManagerInner::new_popup(theme_paths, theme_config),
        }
    }

    /// Watch the config and follow this surface's stylesheets across theme changes
    pub fn watch_files<E: Send + 'static>(
        &mut self,
        config_path: &std::path::Path,
        sender: &async_channel::Sender<E>,
        css_event: fn(PendingReload) -> E,
        config_event: fn(PendingReload) -> E,
    ) {
        let kind = if self.inner.popup.is_some() {
            CssKind::Popup
        } else {
            CssKind::Panel
        };
        // A failed registration must leave the other file source usable
        let config = start_config_watcher(config_path, reload_callback(sender, config_event))
            .inspect_err(|err| tracing::warn!(?err, "failed to start config watcher"))
            .ok();
        let watch = CssWatch::new(kind, reload_callback(sender, css_event), config);
        if let Err(err) = self
            .subscription
            .borrow_mut()
            .insert(watch)
            .update(&self.inner.theme_paths)
        {
            tracing::warn!(?err, "failed to start CSS watcher");
        }
    }

    /// Return the path bundle used by the next reload
    #[must_use]
    pub const fn theme_paths(&self) -> &ThemePaths {
        &self.inner.theme_paths
    }
}

#[derive(Clone)]
pub(super) struct CssManagerInner<P>
where
    P: CssProviderBackend,
{
    // Paths and alpha settings are swapped together during accepted config reloads
    pub(super) theme_paths: ThemePaths,
    pub(super) theme_config: ThemeConfig,
    // Structural CSS always loads below every editable user layer
    pub(super) internal_structure: P,
    pub(super) base: P,
    pub(super) panel: Option<P>,
    pub(super) widgets: Option<P>,
    pub(super) media: Option<P>,
    // Runtime accessibility policy must override every editable panel theme layer
    pub(super) motion_policy: Option<P>,
    pub(super) popup: Option<P>,
}

impl CssManagerInner<CssProvider> {
    fn new_panel(theme_paths: ThemePaths, theme_config: ThemeConfig) -> Self {
        // Provider slots are stable across reloads so GTK registrations do not accumulate
        Self {
            theme_paths,
            theme_config,
            internal_structure: CssProvider::new(),
            base: CssProvider::new(),
            panel: Some(CssProvider::new()),
            widgets: Some(CssProvider::new()),
            media: Some(CssProvider::new()),
            motion_policy: Some(CssProvider::new()),
            popup: None,
        }
    }

    fn new_popup(theme_paths: ThemePaths, theme_config: ThemeConfig) -> Self {
        // Absent panel slots prevent accidental loading of unrelated files
        Self {
            theme_paths,
            theme_config,
            internal_structure: CssProvider::new(),
            base: CssProvider::new(),
            panel: None,
            widgets: None,
            media: None,
            motion_policy: None,
            popup: Some(CssProvider::new()),
        }
    }
}
