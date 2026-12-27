use std::cell::RefCell;
use std::collections::HashMap;

use crate::ui::notifications::test_support::notification;
use unixnotis_ui::icons::DesktopIconIndex;

use super::IconResolverInner;
use crate::ui::icons::cache::IconCache;
use crate::ui::icons::decode::{IconUpdate, IconWorker};
use crate::ui::icons::missing::MissingIconCache;

fn resolver_inner(update_tx: async_channel::Sender<IconUpdate>) -> IconResolverInner {
    IconResolverInner {
        desktop_index: DesktopIconIndex::new(),
        cache: RefCell::new(IconCache::new(16)),
        inflight: RefCell::new(HashMap::new()),
        missing_names: RefCell::new(MissingIconCache::new(16)),
        worker: IconWorker::new(update_tx),
    }
}

#[gtk::test]
fn sender_paths_are_not_resolved_by_client_icon_lookup() {
    let (update_tx, _update_rx) = async_channel::bounded(1);
    let resolver = resolver_inner(update_tx);
    let mut notification = notification(1, "Icon test");
    notification.attribution.badge_icon.clear();
    notification.image.claimed_theme_icon = "icons/folder.png".into();
    notification.image.claimed_desktop_id = "icons/app.desktop".into();
    assert!(resolver.resolve_badge(&notification, 16, 1).is_none());
}

#[gtk::test]
fn standard_theme_icon_name_resolves_through_the_resolver() {
    let (update_tx, _update_rx) = async_channel::bounded(1);
    let resolver = resolver_inner(update_tx);
    assert!(resolver.resolve_icon_name("", 24, 1).is_none());
    let resolution = resolver
        .resolve_icon_name("folder", 24, 1)
        .or_else(|| resolver.resolve_icon_name("folder-symbolic", 24, 1));
    assert!(resolution.is_some());
}
