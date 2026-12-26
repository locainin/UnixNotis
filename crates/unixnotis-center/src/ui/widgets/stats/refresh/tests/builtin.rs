//! Built-in statistic card refresh tests

use std::time::Duration;

use super::super::builtin::RefreshGroup;
use super::stat_item;
use crate::ui::widgets::stats::builtin::worker::BuiltinSample;
use crate::ui::widgets::stats::builtin::BuiltinStat;

#[gtk::test]
fn missing_and_warming_samples_preserve_the_last_good_value() {
    for value in [None, Some(String::new())] {
        let item = stat_item();
        item.apply_value("42%");
        item.inflight.set(true);
        let stat = BuiltinStat::from_command("builtin:cpu").expect("builtin stat");
        let group = RefreshGroup {
            stat: stat.clone(),
            items: vec![item.clone()],
        };
        group.finish(Some(BuiltinSample { stat, value }), Duration::from_secs(1));

        assert_eq!(item.value_label.text(), "42%");
        assert_eq!(item.last_value.borrow().as_deref(), Some("42%"));
        assert!(!item.inflight.get());
        assert!(item.builtin.borrow().is_some());
    }
}
