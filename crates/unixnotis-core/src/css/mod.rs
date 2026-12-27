//! Shared GTK CSS feature gates, theme tokens, and class hooks

// Keep CSS support rules in one place so UI, installer, and checker stay aligned
pub mod features;
// Shared class names stop theme hooks from drifting between widgets
pub mod hooks;
// Reference parsing is shared by preset review and GTK-side rebasing
pub mod references;
// Token builders keep legacy colors and newer custom properties in sync
pub mod tokens;
// URI byte checks are shared by import policy and runtime rebasing
mod uri;
// Keep the shared CSS-size policy separate from this module façade
mod limits;

pub use self::features::{
    gtk_css_features_for_version, gtk_css_features_from_version_string, GtkCssFeatures,
    GTK_MIN_VERSION_LABEL,
};
pub use self::limits::MAX_CSS_FILE_BYTES;
pub use self::references::{
    collect_css_import_dependency_values, collect_css_import_url_spans,
    collect_css_import_value_spans, collect_css_import_values, collect_css_url_spans,
    collect_css_url_values, CssImportReference, CssReference, CssReferenceError, CssUrlSpan,
};
pub use self::tokens::{
    build_legacy_theme_color_overrides, build_modern_theme_custom_properties,
    theme_card_style_values, ThemeCardStyleValues,
};
pub use self::uri::has_valid_percent_encoding;
