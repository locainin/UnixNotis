//! Submit one sample per source and restore every waiting card

use std::time::{Duration, Instant};

use gtk::glib;

use super::super::{render::apply_cached_value, style::apply_battery_state, StatItem};
use crate::ui::widgets::stats::builtin::worker::{
    BuiltinJob, BuiltinSample, BuiltinWorker, SubmitOutcome,
};
use crate::ui::widgets::stats::builtin::BuiltinStat;

pub(super) struct RefreshGroup {
    pub(super) stat: BuiltinStat,
    pub(super) items: Vec<StatItem>,
}

impl RefreshGroup {
    pub(super) fn refresh(self, base_interval: Duration) {
        let (tx, rx) = async_channel::bounded(1);
        // Keep the original reader until a replacement arrives from the worker
        let outcome = BuiltinWorker::global().submit(BuiltinJob {
            stat: self.stat.clone(),
            respond: tx,
        });
        match outcome {
            SubmitOutcome::Submitted => {
                glib::MainContext::default().spawn_local(async move {
                    self.finish(rx.recv().await.ok(), base_interval);
                });
            }
            SubmitOutcome::QueueFull => self.finish(None, base_interval),
            SubmitOutcome::WorkerUnavailable => {
                // Only startup failure falls back to a synchronous sample
                let sample = BuiltinSample::read(self.stat.clone());
                self.finish(Some(sample), base_interval);
            }
        }
    }

    pub(super) fn finish(self, sample: Option<BuiltinSample>, base_interval: Duration) {
        // A full queue and a dropped response both leave the original reader available for retry
        let sample = sample.unwrap_or(BuiltinSample {
            stat: self.stat,
            value: None,
            battery: None,
        });
        // A direction change is visible even when the percentage stays constant
        let power_changed = sample.battery.is_some_and(|state| {
            self.items
                .first()
                .is_some_and(|item| apply_battery_state(item.root(), state))
        });
        let now = Instant::now();
        for item in self.items {
            item.restore_builtin_sample(&sample, now, base_interval, power_changed);
        }
    }
}

impl StatItem {
    fn restore_builtin_sample(
        &self,
        sample: &BuiltinSample,
        now: Instant,
        base_interval: Duration,
        power_changed: bool,
    ) {
        self.inflight.set(false);
        *self.builtin.borrow_mut() = Some(sample.stat.clone());
        let changed = match sample.value.as_deref() {
            None => {
                apply_cached_value(&self.value_label, &self.last_value);
                self.refresh_backoff
                    .borrow_mut()
                    .note_error(now, base_interval);
                return;
            }
            // A reader warming up has no delta yet, but does not need error backoff
            Some("") => {
                apply_cached_value(&self.value_label, &self.last_value);
                false
            }
            Some(value) => self.apply_value(value),
        };
        self.refresh_backoff.borrow_mut().note_success(
            now,
            base_interval,
            changed || power_changed,
        );
    }
}
