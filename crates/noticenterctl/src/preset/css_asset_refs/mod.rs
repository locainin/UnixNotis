//! CSS asset discovery, validation, and bundle-only rewriting

mod collect;
mod file_url;
mod model;
mod parse;
mod paths;
mod rewrite;

pub use collect::collect_external_css_asset_refs;
pub(super) use collect::{
    collect_external_css_asset_refs_from_bundle, collect_external_css_asset_refs_from_collected,
    collect_local_css_asset_paths_from_captures,
};
pub use file_url::{classify_file_url, FileUrlClassification};
pub use model::{ExternalCssAssetRef, HostSpecificCssAssetRef};
pub use parse::{collect_import_dependency_values, CssImportReference};
pub use paths::has_css_extension;
pub(super) use paths::{asset_path_reason, read_css_text};
pub(super) use rewrite::rewrite_host_specific_css_asset_refs_in_sources;
