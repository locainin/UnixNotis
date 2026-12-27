//! Statistic card dispatch tests

use gtk::prelude::*;
use std::time::{Duration, Instant};
use unixnotis_core::{IconAssetResolver, WidgetsConfig};

use super::super::dispatch::dispatch_refreshes;
use super::stat_item;
use crate::ui::widgets::stats::{
    builtin::{worker::BuiltinSample, BuiltinStatKey},
    StatItem,
};

#[gtk::test]
fn missing_card_source_renders_the_placeholder() {
    let item = stat_item();
    let groups = dispatch_refreshes(
        std::slice::from_ref(&item),
        Instant::now(),
        Duration::from_secs(1),
        false,
    );
    assert!(groups.is_empty());
    assert_eq!(item.value_label.text(), "n/a");
    assert_eq!(item.last_value.borrow().as_deref(), Some("n/a"));
}

#[gtk::test]
fn shared_readers_skip_hidden_and_busy_cards() {
    let widgets = WidgetsConfig::default();
    let resolver = IconAssetResolver::new(std::path::Path::new("."));
    let card = |i: usize| StatItem::new(widgets.stats[i].clone(), &resolver);
    let items = [card(0), card(0), card(1), card(1)];
    items[0].apply_value("41%");
    items[3].root().set_visible(false);
    let now = Instant::now();

    let mut groups = dispatch_refreshes(&items, now, Duration::from_secs(1), false);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[&BuiltinStatKey::Cpu].items.len(), 2);
    assert_eq!(groups[&BuiltinStatKey::Memory].items.len(), 1);
    assert!(!items[3].inflight.get());

    // A forced refresh must still respect the outstanding sample for each source
    assert!(dispatch_refreshes(&items, now, Duration::from_secs(1), true).is_empty());

    let cpu = groups.remove(&BuiltinStatKey::Cpu).expect("CPU reader");
    let sample = BuiltinSample {
        stat: cpu.stat.clone(),
        value: Some("42%".to_string()),
    };
    cpu.finish(Some(sample), Duration::from_secs(1));
    for item in &items[..2] {
        assert_eq!(item.value_label.text(), "42%");
        assert!(!item.inflight.get());
        assert!(item.builtin.borrow().is_some());
    }

    // Losing a response must release the card without erasing its last good value
    items[2].apply_value("64%");
    groups
        .remove(&BuiltinStatKey::Memory)
        .expect("memory reader")
        .finish(None, Duration::from_secs(1));
    assert_eq!(items[2].value_label.text(), "64%");
    assert!(!items[2].inflight.get());
    assert!(items[2].builtin.borrow().is_some());
}
