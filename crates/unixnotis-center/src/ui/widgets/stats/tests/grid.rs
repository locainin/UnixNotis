use gtk::prelude::*;
use std::time::{Duration, Instant};
use unixnotis_core::{IconAssetResolver, WidgetsConfig};

use super::StatGrid;

#[gtk::test]
fn stat_deadline_excludes_hidden_grids() {
    let resolver = IconAssetResolver::new(std::path::Path::new("."));
    let config = WidgetsConfig::default();
    let grid = StatGrid::new(&config, &resolver).expect("stat grid");
    let now = Instant::now();
    assert_eq!(grid.next_refresh_in(now), Some(Duration::ZERO));
    grid.root().set_visible(false);
    assert_eq!(grid.next_refresh_in(now), None);
}
