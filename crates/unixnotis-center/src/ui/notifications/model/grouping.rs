//! Grouping key normalization and list consistency helpers

use std::borrow::Cow;
use std::rc::Rc;

use super::types::{FilterQuery, NotificationCounts, NotificationList};

impl NotificationList {
    pub(in crate::ui::notifications) fn intern_key(&mut self, key: &str) -> Rc<str> {
        let normalized = self.normalize_group_key(key);
        if let Some(value) = self.interned.get(normalized.as_ref()) {
            return value.clone();
        }
        // Normalize app names to avoid duplicate groups from case/whitespace variations
        let value: Rc<str> = Rc::from(normalized.as_ref());
        self.interned.insert(value.clone());
        value
    }

    pub(in crate::ui::notifications) fn normalize_group_key<'a>(
        &self,
        key: &'a str,
    ) -> Cow<'a, str> {
        // Trim outer whitespace to avoid duplicate groups from padded app names
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return Cow::Borrowed("");
        }
        let mut normalized = String::new();
        // Track normalization to avoid allocations when the key is already clean
        let mut changed = false;
        for ch in trimmed.chars() {
            if is_ignorable_group_char(ch) {
                // Strip invisible characters to keep visually identical names grouped
                changed = true;
                continue;
            }
            if ch.is_ascii_uppercase() {
                // ASCII-only casing keeps stable group keys without locale-dependent transforms
                normalized.push(ch.to_ascii_lowercase());
                changed = true;
            } else {
                normalized.push(ch);
            }
        }
        if normalized.is_empty() {
            return Cow::Borrowed("");
        }
        if changed {
            return Cow::Owned(normalized);
        }
        // Trim-only normalization keeps display text stable while grouping remains consistent
        Cow::Borrowed(trimmed)
    }

    pub(in crate::ui::notifications) fn expected_list_len(&self) -> usize {
        // Sum visible group block sizes so incremental updates can detect stale spans
        self.group_order
            .iter()
            .filter_map(|key| self.grouped_cache.get(key).map(|ids| (key, ids)))
            .filter_map(|(key, ids)| {
                let visible = self.visible_ids_for_group(ids);
                if visible.is_empty() {
                    return None;
                }
                Some(self.group_block_len(key, visible.as_ref()))
            })
            .sum()
    }

    pub(in crate::ui::notifications) fn group_has_visible_entries(&self, ids: &[u32]) -> bool {
        if !self.filter_active() {
            return !ids.is_empty();
        }
        ids.iter().any(|id| {
            self.entries
                .get(id)
                .is_some_and(|entry| self.entry_matches_filter(&entry.view))
        })
    }

    pub(in crate::ui::notifications) fn visible_ids_for_group<'a>(
        &self,
        ids: &'a [u32],
    ) -> Cow<'a, [u32]> {
        if !self.filter_active() {
            return Cow::Borrowed(ids);
        }
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(entry) = self.entries.get(id) {
                if self.entry_matches_filter(&entry.view) {
                    out.push(*id);
                }
            }
        }
        Cow::Owned(out)
    }

    pub(in crate::ui::notifications) fn normalize_filter_query(
        &self,
        query: &str,
    ) -> Option<FilterQuery> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.is_ascii() {
            // ASCII queries are the common case for app names and quick search input
            // Keep that path cheap and avoid full Unicode lowercasing work
            return Some(FilterQuery {
                text: trimmed.to_ascii_lowercase().into_boxed_str(),
                ascii_only: true,
            });
        }
        // Non-ASCII queries still use full Unicode lowercasing so matching stays correct
        Some(FilterQuery {
            text: trimmed.to_lowercase().into_boxed_str(),
            ascii_only: false,
        })
    }

    pub(in crate::ui::notifications) const fn filter_active(&self) -> bool {
        self.filter_query.is_some() || self.time_slice.is_some()
    }

    pub(in crate::ui) fn arrival_times(&self) -> impl Iterator<Item = i64> + '_ {
        self.entries
            .values()
            .map(|entry| entry.view.received_at_unix_seconds)
    }

    pub(in crate::ui) fn notification_counts(&self) -> NotificationCounts {
        let total = self.total_count();
        if !self.filter_active() {
            return NotificationCounts {
                matching: total,
                total,
                filter_active: false,
            };
        }
        // Count notifications rather than GTK rows because each group adds a header row
        let matching = self
            .active_order
            .iter()
            .chain(&self.history_order)
            .filter_map(|id| self.entries.get(id))
            .filter(|entry| self.entry_matches_filter(&entry.view))
            .count();
        NotificationCounts {
            matching,
            total,
            filter_active: true,
        }
    }

    pub(in crate::ui::notifications) fn entry_matches_filter(
        &self,
        view: &unixnotis_core::NotificationView,
    ) -> bool {
        if self
            .time_slice
            .as_ref()
            .is_some_and(|range| !range.contains(&view.received_at_unix_seconds))
        {
            return false;
        }
        let Some(query) = self.filter_query.as_ref() else {
            return true;
        };
        contains_casefold(&view.attribution.display_name, query)
            || contains_casefold(&view.attribution.claimed_name, query)
            || contains_casefold(&view.attribution.diagnostic_detail, query)
            || contains_casefold(&view.summary, query)
            || contains_casefold(&view.body, query)
    }
}

fn is_ignorable_group_char(ch: char) -> bool {
    // Strip control/zero-width characters to keep grouping stable for visually identical names
    ch.is_control()
        || matches!(
            ch,
            '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}'
        )
}

fn contains_casefold(haystack: &str, query: &FilterQuery) -> bool {
    if query.ascii_only {
        // Most search input is plain ASCII, so scan the existing bytes directly
        // This avoids allocating a lowered copy of every app, summary, and body string
        return contains_ascii_casefold(haystack.as_bytes(), query.text.as_bytes());
    }
    // Unicode queries still need full lowercasing so non-ASCII matches keep the same behavior
    haystack.to_lowercase().contains(query.text.as_ref())
}

fn contains_ascii_casefold(haystack: &[u8], needle_lower: &[u8]) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if needle_lower.len() > haystack.len() {
        return false;
    }
    // Byte windows are enough here because the query itself is ASCII-only
    // Any non-ASCII bytes in the haystack simply compare as-is
    haystack
        .windows(needle_lower.len())
        .any(|window| window.eq_ignore_ascii_case(needle_lower))
}

#[cfg(test)]
#[path = "tests/grouping.rs"]
mod tests;
