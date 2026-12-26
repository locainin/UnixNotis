//! Result types for one CSS file load

/// Source used for the CSS bytes passed to GTK
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CssLayerSource {
    /// Non-empty configured CSS was read from disk
    Custom,
    /// An intentionally empty file used embedded defaults
    EmptyFallback,
    /// A read error caused embedded defaults to be used
    ReadFailureFallback,
}

/// Internal result from loading one configured stylesheet
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::css) struct CssFileLoadResult {
    pub(in crate::css) source: CssLayerSource,
    pub(in crate::css) error: Option<String>,
}

impl CssFileLoadResult {
    pub(in crate::css) const fn custom() -> Self {
        Self {
            source: CssLayerSource::Custom,
            error: None,
        }
    }

    pub(in crate::css) const fn empty_fallback() -> Self {
        Self {
            source: CssLayerSource::EmptyFallback,
            error: None,
        }
    }

    pub(in crate::css) const fn read_failure(error: String) -> Self {
        Self {
            source: CssLayerSource::ReadFailureFallback,
            error: Some(error),
        }
    }
}

#[cfg(test)]
#[path = "tests/model.rs"]
mod tests;
