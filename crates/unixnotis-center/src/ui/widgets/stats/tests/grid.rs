use gtk::prelude::*;
use std::time::{Duration, Instant};
use unixnotis_core::{IconAssetResolver, StatWidgetConfig, WidgetsConfig};

use super::StatGrid;

#[gtk::test]
fn stat_deadline_tracks_visible_items_and_backoff() {
    let resolver = IconAssetResolver::new(std::path::Path::new("."));
    let config = WidgetsConfig {
        stats: vec![StatWidgetConfig {
            enabled: true,
            ..StatWidgetConfig::default()
        }],
        ..WidgetsConfig::default()
    };
    let grid = StatGrid::new(&config, &resolver).expect("stat grid");
    let now = Instant::now();
    assert_eq!(grid.next_refresh_in(now), Some(Duration::ZERO));
    // A stat with no configured source settles on a placeholder synchronously
    grid.refresh(Duration::from_secs(10), false);
    assert!(grid
        .next_refresh_in(now)
        .is_some_and(|delay| delay > Duration::ZERO));
    assert_eq!(
        grid.next_refresh_in(now + Duration::from_secs(100)),
        Some(Duration::ZERO)
    );
    grid.root().set_visible(false);
    assert_eq!(grid.next_refresh_in(now), None);
}
