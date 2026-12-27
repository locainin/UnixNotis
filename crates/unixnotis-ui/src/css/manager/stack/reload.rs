//! CSS layer loading and explicit reload reporting

use std::path::Path;

use unixnotis_core::{
    build_theme_css, ThemeConfig, ThemePaths, DEFAULT_MEDIA_CSS, DEFAULT_PANEL_CSS,
    DEFAULT_POPUP_CSS, DEFAULT_WIDGETS_CSS, INTERNAL_STRUCTURE_CSS, MOTION_POLICY_CSS,
};

use super::super::super::loader::load_provider_with_overrides;
use super::super::super::overrides::{
    build_panel_overrides, build_popup_overrides, build_widgets_overrides,
};
use super::super::layers::CssProviderLayer;
use super::super::provider::CssProviderBackend;
use super::super::report::{CssLayerReload, CssReloadReport};
use super::model::{CssManager, CssManagerInner};

impl CssManager {
    /// Reload CSS from disk or fall back to embedded defaults
    #[must_use]
    pub fn reload(&self, fallback: &str) -> CssReloadReport {
        // The public wrapper keeps backend details out of callers
        self.inner.reload(fallback)
    }

    /// Return whether the providers need reloading after a config save
    pub fn update_theme(&mut self, theme_paths: ThemePaths, theme_config: ThemeConfig) -> bool {
        let changed =
            self.inner.theme_paths != theme_paths || self.inner.theme_config != theme_config;
        if changed {
            self.inner.update_theme(theme_paths, theme_config);
        }
        // Retry incomplete watches even when the user only edited a policy field
        let mut subscription = self.subscription.borrow_mut();
        let Some(watch) = subscription.as_mut() else {
            return changed;
        };
        match watch.update(&self.inner.theme_paths) {
            Ok(restarted) => changed || restarted,
            Err(error) => {
                tracing::warn!(?error, "failed to switch CSS watches");
                // Without a working watcher, config saves are a chance to recover CSS
                true
            }
        }
    }
}

impl<P> CssManagerInner<P>
where
    P: CssProviderBackend,
{
    pub(super) fn reload(&self, fallback: &str) -> CssReloadReport {
        let mut loaded = Vec::new();
        // Structural fallbacks always load below every user-controlled layer
        self.internal_structure
            .load_css_data(INTERNAL_STRUCTURE_CSS);

        // Load base tokens first, then only the layers registered for this surface
        let paths = &self.theme_paths;
        loaded.push(load_layer(
            CssProviderLayer::Base,
            &self.base,
            &paths.base_css,
            fallback,
            &build_theme_css(&self.theme_config),
        ));
        if let Some(provider) = &self.panel {
            loaded.push(load_layer(
                CssProviderLayer::Panel,
                provider,
                &paths.panel_css,
                DEFAULT_PANEL_CSS,
                &build_panel_overrides(&self.theme_config),
            ));
        }
        if let Some(provider) = &self.widgets {
            loaded.push(load_layer(
                CssProviderLayer::Widgets,
                provider,
                &paths.widgets_css,
                DEFAULT_WIDGETS_CSS,
                &build_widgets_overrides(&self.theme_config),
            ));
        }
        if let Some(provider) = &self.media {
            loaded.push(load_layer(
                CssProviderLayer::Media,
                provider,
                &paths.media_css,
                DEFAULT_MEDIA_CSS,
                "",
            ));
        }
        if let Some(provider) = &self.popup {
            loaded.push(load_layer(
                CssProviderLayer::Popup,
                provider,
                &paths.popup_css,
                DEFAULT_POPUP_CSS,
                &build_popup_overrides(&self.theme_config),
            ));
        }

        if let Some(motion_policy) = self.motion_policy.as_ref() {
            // This fixed policy is intentionally loaded after every editable panel layer
            motion_policy.load_css_data(MOTION_POLICY_CSS);
        }

        // Callers receive every layer outcome instead of a lossy success count
        CssReloadReport { layers: loaded }
    }

    pub(super) fn update_theme(&mut self, theme_paths: ThemePaths, theme_config: ThemeConfig) {
        // The next reload must observe paths and generated tokens from one config
        self.theme_paths = theme_paths;
        self.theme_config = theme_config;
    }
}

fn load_layer(
    layer: CssProviderLayer,
    provider: &impl CssProviderBackend,
    path: &Path,
    fallback: &str,
    overrides: &str,
) -> CssLayerReload {
    let result = load_provider_with_overrides(
        |data| provider.load_css_data(data),
        path,
        fallback,
        overrides,
        layer == CssProviderLayer::Base,
    );
    CssLayerReload {
        layer,
        path: path.to_owned(),
        source: result.source,
        error: result.error,
    }
}
