//! Statistic card value rendering

use std::cell::RefCell;
use std::rc::Rc;

use super::StatItem;

pub(super) fn apply_cached_value(label: &gtk::Label, cache: &Rc<RefCell<Option<String>>>) {
    if let Some(value) = cache.borrow().as_ref() {
        // Stable values avoid an unnecessary GTK property update
        if label.text().as_str() != value {
            label.set_text(value);
        }
    } else if label.text().as_str() != "n/a" {
        // Missing samples share one predictable fallback label
        label.set_text("n/a");
    }
}

impl StatItem {
    pub(super) fn apply_value(&self, value: &str) -> bool {
        if self.last_value.borrow().as_deref() == Some(value) {
            return false;
        }
        // Cache and label change together so fallback reads remain accurate
        self.value_label.set_text(value);
        *self.last_value.borrow_mut() = Some(value.to_string());
        true
    }
}

pub(super) fn stat_meter(label: &gtk::Label) -> gtk::ProgressBar {
    use gtk::prelude::*;
    let meter = gtk::ProgressBar::new();
    meter.add_css_class(unixnotis_core::hooks::stat_card::METER);
    meter.set_visible(false);
    let bar = meter.clone();
    // Built-ins, plugins and commands already publish the last good reading here
    label.connect_label_notify(move |label| {
        let fraction = meter_fraction(&label.text());
        if let Some(value) = fraction {
            bar.set_fraction(value);
        }
        bar.set_visible(fraction.is_some());
    });
    meter
}

fn meter_fraction(text: &str) -> Option<f64> {
    let text = text.trim();
    let (value, total) = if let Some(percent) = text.strip_suffix('%') {
        (percent, 100.0)
    } else {
        // Memory reports used/total followed by a shared unit
        let (value, capacity) = text.split_once('/')?;
        (
            value,
            capacity.split_whitespace().next()?.parse::<f64>().ok()?,
        )
    };
    let value = value.trim().parse::<f64>().ok()?;
    (total.is_finite() && total > 0.0 && (0.0..=total).contains(&value)).then(|| value / total)
}
