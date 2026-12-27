//! Widget refresh scheduling for `UiState`
//!
//! Maintains deadline-based polling cadence and `GLib` timer lifecycle

use std::time::{Duration, Instant};

use gtk::glib;
use tracing::info;
use unixnotis_core::PanelDebugLevel;

use crate::control::UiEvent;
use crate::diagnostics::{panel_debug as debug, performance as perf_probe};

use super::super::UiState;

impl UiState {
    pub(in crate::ui) fn refresh_widgets(&mut self, force: bool) {
        // Global refresh entry counter helps compare open vs settled churn
        perf_probe::refresh_widgets_called();
        let now = Instant::now();
        if self.clock_due.is_some_and(|deadline| deadline <= now) {
            self.clock_due = self.panel.refresh_heading(&self.config.panel);
        }
        let fast_ms = self.config.widgets.refresh_interval_ms;
        let slow_ms = self.config.widgets.refresh_interval_slow_ms;
        if debug::allows(PanelDebugLevel::Verbose) {
            info!(force, fast_ms, slow_ms, "widget refresh tick");
        }

        // Fast controls expose per-widget deadlines so stable sliders do not
        // keep the whole panel on a one-second wakeup loop
        let fast_base = Duration::from_millis(fast_ms.max(1));
        let volume_due = self
            .volume
            .as_ref()
            .and_then(|widget| widget.next_poll_in(now, fast_base))
            .is_some_and(is_due_delay);
        let brightness_due = self
            .brightness
            .as_ref()
            .and_then(|widget| widget.next_poll_in(now, fast_base))
            .is_some_and(is_due_delay);
        let fast_due = force || (fast_ms > 0 && (volume_due || brightness_due));
        if fast_due {
            perf_probe::refresh_fast_lane_due();
            if let Some(volume) = self.volume.as_ref() {
                if force || volume_due {
                    perf_probe::refresh_volume_called();
                    volume.refresh(fast_base, force);
                }
            }
            if let Some(brightness) = self.brightness.as_ref() {
                if force || brightness_due {
                    perf_probe::refresh_brightness_called();
                    brightness.refresh(fast_base, force);
                }
            }
        }

        // Slow cadence is reserved for less dynamic controls to keep idle CPU low
        let toggles_due =
            force || interval_due(now, self.last_slow_refresh, slow_ms).is_some_and(is_due_delay);
        if toggles_due {
            perf_probe::refresh_slow_lane_due();
            if let Some(toggles) = self.toggles.as_ref() {
                if force || toggles.needs_polling() {
                    perf_probe::refresh_toggles_called();
                    toggles.refresh(force);
                }
            }
            self.last_slow_refresh = Some(now);
        }

        // Widget-level backoff logic scales from this baseline
        let slow_base = Duration::from_millis(slow_ms);
        if let Some(stats) = self.stats.as_ref() {
            if force || (slow_ms > 0 && stats.next_refresh_in(now) == Some(Duration::ZERO)) {
                perf_probe::refresh_stats_called();
                stats.refresh(slow_base, force);
            }
        }
        if let Some(cards) = self.cards.as_ref() {
            if force || cards.next_refresh_in(now, slow_ms > 0) == Some(Duration::ZERO) {
                perf_probe::refresh_cards_called();
                cards.refresh(slow_base, force);
            }
        }
    }

    pub(in crate::ui) fn start_refresh_timer(&mut self) {
        if self.refresh_source.is_some() {
            return;
        }
        let now = Instant::now();
        // Arm a one-shot timer for the nearest widget deadline rather than
        // running a fixed periodic tick
        let Some(delay) = self.next_refresh_delay(now) else {
            return;
        };
        let delay = delay.max(Duration::from_millis(1));
        let event_tx = self.event_tx.clone();
        // Keep ownership until delivery, including time spent waiting for a full UI queue
        self.refresh_source = Some(glib::MainContext::default().spawn_local(async move {
            glib::timeout_future(delay).await;
            let _ = event_tx.send(UiEvent::RefreshWidgets).await;
        }));
        perf_probe::refresh_timer_armed();
        self.log_debug(PanelDebugLevel::Info, move || {
            format!("refresh timer armed for {} ms", delay.as_millis())
        });
    }

    fn next_refresh_delay(&self, now: Instant) -> Option<Duration> {
        let widgets = &self.config.widgets;
        let fast = Duration::from_millis(widgets.refresh_interval_ms);
        let slow = widgets.refresh_interval_slow_ms;
        let slider_delay = |slider: &crate::ui::widgets::CommandSlider| {
            if fast.is_zero() {
                None
            } else {
                slider.next_poll_in(now, fast)
            }
        };
        let toggle_delay = self.toggles.as_ref().and_then(|grid| {
            if grid.needs_polling() {
                interval_due(now, self.last_slow_refresh, slow)
            } else {
                None
            }
        });
        let stat_delay = if slow == 0 {
            None
        } else {
            self.stats
                .as_ref()
                .and_then(|grid| grid.next_refresh_in(now))
        };
        // Calendar changes are based on the local date even when command polling is off
        let card_delay = self
            .cards
            .as_ref()
            .and_then(|grid| grid.next_refresh_in(now, slow > 0));
        [
            self.volume.as_ref().and_then(slider_delay),
            self.brightness.as_ref().and_then(slider_delay),
            toggle_delay,
            stat_delay,
            card_delay,
            self.clock_due
                .map(|deadline| deadline.saturating_duration_since(now)),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    pub(in crate::ui) fn stop_refresh_timer(&mut self) {
        if let Some(task) = self.refresh_source.take() {
            // Aborting a completed task is safe if its UI event is already queued
            task.abort();
        }
        self.log_debug(PanelDebugLevel::Info, || {
            "refresh timer stopped".to_string()
        });
    }

    pub(in crate::ui) fn restart_refresh_timer(&mut self) {
        if self.panel_visible {
            self.stop_refresh_timer();
            self.start_refresh_timer();
        }
    }
}

fn interval_due(now: Instant, last: Option<Instant>, interval_ms: u64) -> Option<Duration> {
    if interval_ms == 0 {
        // Zero disables this interval lane completely
        return None;
    }
    let base = Duration::from_millis(interval_ms);
    Some(match last {
        Some(last) => base.saturating_sub(now.saturating_duration_since(last)),
        None => Duration::ZERO,
    })
}

fn is_due_delay(delay: Duration) -> bool {
    // Treat sub-millisecond jitter as due so one-shot scheduling does not spin
    delay <= Duration::from_millis(1)
}

#[cfg(test)]
#[path = "tests/refresh.rs"]
mod tests;
