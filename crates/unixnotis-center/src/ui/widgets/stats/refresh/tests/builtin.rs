//! Built-in statistic card refresh tests

use std::time::{Duration, Instant};
use unixnotis_core::css::hooks::panel_shell;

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
        group.finish(
            Some(BuiltinSample {
                stat,
                value,
                battery: None,
            }),
            Duration::from_secs(1),
        );

        assert_eq!(item.value_label.text(), "42%");
        assert_eq!(item.last_value.borrow().as_deref(), Some("42%"));
        assert!(!item.inflight.get());
        assert!(item.builtin.borrow().is_some());
    }
}

#[gtk::test]
fn battery_updates_panel_even_at_constant_level() {
    use crate::ui::widgets::stats::builtin::BatteryState;
    use gtk::prelude::*;
    let item = stat_item();
    let panel = gtk::Box::default();
    panel.add_css_class(panel_shell::ROOT);
    panel.append(item.root());
    let base = Duration::from_secs(10);
    let finish = |state| {
        let stat = BuiltinStat::from_command("builtin:battery").expect("built-in battery reader");
        let group = RefreshGroup {
            stat: stat.clone(),
            items: vec![item.clone()],
        };
        group.finish(
            Some(BuiltinSample {
                stat,
                value: Some("42%".into()),
                battery: Some(state),
            }),
            base,
        );
    };
    finish(BatteryState::Charging);
    assert!(panel.has_css_class(panel_shell::CHARGING));
    finish(BatteryState::Discharging);
    assert!(!panel.has_css_class(panel_shell::CHARGING));
    assert!(panel.has_css_class(panel_shell::ON_BATTERY));
    finish(BatteryState::Neutral);
    assert!(!panel.has_css_class(panel_shell::ON_BATTERY));

    // Three different directions at 42% should not trigger stable-value backoff
    assert!(item
        .refresh_backoff
        .borrow()
        .next_due_in(Instant::now())
        .is_some_and(|delay| delay <= base));

    // An in-flight result from a replaced grid must not style its former panel
    panel.remove(item.root());
    finish(BatteryState::Charging);
    assert!(!panel.has_css_class(panel_shell::CHARGING));
}
