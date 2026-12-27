//! Statistic card refresh tests mirrored by source type

mod builtin;
mod dispatch;

use crate::ui::widgets::stats::StatItem;
use unixnotis_core::{IconAssetResolver, StatWidgetConfig};

fn stat_item() -> StatItem {
    let resolver = IconAssetResolver::new(std::path::Path::new("."));
    StatItem::new(StatWidgetConfig::default(), &resolver)
}
