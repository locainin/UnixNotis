use super::{interval_due, is_due_delay};
use std::time::Duration;
use std::time::Instant;

#[test]
fn interval_due_returns_none_when_lane_is_disabled() {
    let now = Instant::now();

    // Zero intervals are the config-level opt-out for a polling lane
    assert_eq!(interval_due(now, Some(now), 0), None);
}

#[test]
fn interval_due_runs_immediately_without_a_previous_tick() {
    let now = Instant::now();

    // First refresh should not wait a full interval after the panel opens
    assert_eq!(interval_due(now, None, 1_000), Some(Duration::ZERO));
}

#[test]
fn interval_due_saturates_when_the_previous_tick_is_old() {
    let now = Instant::now();
    let last = now
        .checked_sub(Duration::from_secs(10))
        .expect("test instant should support a ten-second offset");

    // Long sleep or resume gaps should not underflow the remaining delay
    assert_eq!(interval_due(now, Some(last), 1_000), Some(Duration::ZERO));
}

#[test]
fn interval_due_reports_remaining_delay_before_deadline() {
    let now = Instant::now();
    let last = now
        .checked_sub(Duration::from_millis(250))
        .expect("test instant should support a 250-millisecond offset");

    assert_eq!(
        interval_due(now, Some(last), 1_000),
        Some(Duration::from_millis(750))
    );
}

#[test]
fn sub_millisecond_refresh_delay_counts_as_due() {
    // GLib timers are millisecond-granularity, so tiny delays should not spin
    assert!(is_due_delay(Duration::from_micros(500)));
}

#[test]
fn larger_refresh_delay_waits_for_the_next_timer() {
    assert!(!is_due_delay(Duration::from_millis(2)));
}

use crate::control::UiEvent;
use crate::ui::test_state::state;
use crate::ui::widgets::{cards::CardGrid, stats::StatGrid};
use unixnotis_core::{CardWidgetConfig, CommandSpec, StatWidgetConfig};

#[gtk::test]
fn zero_slow_interval_disables_periodic_reads_but_keeps_calendar_deadlines() {
    let (_directory, mut state) = state();
    let widgets = &mut state.config.widgets;
    widgets.refresh_interval_slow_ms = 0;
    widgets.stats.push(StatWidgetConfig {
        enabled: true,
        cmd: Some(CommandSpec::direct("printf", ["42"])),
        ..StatWidgetConfig::default()
    });
    widgets.cards.push(CardWidgetConfig {
        enabled: true,
        cmd: Some(CommandSpec::direct("printf", ["Example"])),
        ..CardWidgetConfig::default()
    });
    state.stats = StatGrid::new(widgets, &state.widget_icon_resolver);
    state.cards = CardGrid::new(widgets, &state.widget_icon_resolver);
    assert_eq!(state.next_refresh_delay(Instant::now()), None);
    // A fast-lane tick must not dispatch the disabled slow lane either
    state.refresh_widgets(false);
    assert_eq!(
        state
            .stats
            .as_ref()
            .expect("stats grid")
            .next_refresh_in(Instant::now()),
        Some(Duration::ZERO)
    );

    state.config.widgets.cards.push(CardWidgetConfig {
        enabled: true,
        kind: Some("calendar".to_owned()),
        ..CardWidgetConfig::default()
    });
    state.cards = CardGrid::new(&state.config.widgets, &state.widget_icon_resolver);
    assert_eq!(
        state.next_refresh_delay(Instant::now()),
        Some(Duration::ZERO)
    );
    state.refresh_widgets(false);
    let midnight = state.next_refresh_delay(Instant::now()).expect("next day");
    assert!(midnight > Duration::ZERO && midnight <= Duration::from_hours(26));
    // An overdue command takes priority over the next calendar boundary
    state.config.widgets.refresh_interval_slow_ms = 1_000;
    assert_eq!(
        state.next_refresh_delay(Instant::now()),
        Some(Duration::ZERO)
    );
}

#[gtk::test]
fn static_cards_do_not_arm_a_timer() {
    let (_dir, mut state) = state();
    state.config.widgets.cards.push(CardWidgetConfig {
        enabled: true,
        subtitle: Some("Local notes".into()),
        ..CardWidgetConfig::default()
    });
    state.cards = CardGrid::new(&state.config.widgets, &state.widget_icon_resolver);
    assert_eq!(state.next_refresh_delay(Instant::now()), None);
}

fn arm_refresh(state: &mut crate::ui::UiState) -> async_channel::Receiver<UiEvent> {
    let (sender, receiver) = async_channel::bounded(1);
    state.event_tx = sender;
    state.panel_visible = true;
    state.config.widgets.stats.push(StatWidgetConfig {
        enabled: true,
        cmd: Some(CommandSpec::direct("printf", ["42"])),
        ..StatWidgetConfig::default()
    });
    state.stats = StatGrid::new(&state.config.widgets, &state.widget_icon_resolver);
    state.start_refresh_timer();
    receiver
}

#[gtk::test]
fn full_queue_delays_the_refresh_instead_of_losing_it() {
    let (_dir, mut state) = state();
    let receiver = arm_refresh(&mut state);
    state
        .event_tx
        .try_send(UiEvent::FilterChanged)
        .expect("fill queue");
    let context = gtk::glib::MainContext::default();
    context.block_on(gtk::glib::timeout_future(Duration::from_millis(40)));
    assert!(matches!(receiver.try_recv(), Ok(UiEvent::FilterChanged)));
    context.block_on(gtk::glib::timeout_future(Duration::from_millis(20)));
    let tick = receiver.try_recv().expect("delayed refresh");
    assert!(matches!(tick, UiEvent::RefreshWidgets));
    state.handle_event(tick);
    assert!(state
        .next_refresh_delay(Instant::now())
        .is_some_and(|delay| !delay.is_zero()));
    state.stop_refresh_timer();
}

#[gtk::test]
fn stopping_after_expiry_does_not_cancel_a_new_timer() {
    let (_dir, mut state) = state();
    let receiver = arm_refresh(&mut state);
    let context = gtk::glib::MainContext::default();
    context.block_on(gtk::glib::timeout_future(Duration::from_millis(40)));
    let expired = receiver.try_recv().expect("refresh queued");
    state.stop_refresh_timer();
    state.start_refresh_timer();
    state.handle_event(expired);
    // The stale event must not refresh the new grid or discard its pending source
    assert_eq!(
        state.next_refresh_delay(Instant::now()),
        Some(Duration::ZERO)
    );
    assert!(state.refresh_source.is_some());
    state.stop_refresh_timer();
}

#[gtk::test]
fn placeholder_stats_do_not_arm_a_timer() {
    let (_dir, mut state) = state();
    state.config.widgets.stats.push(StatWidgetConfig {
        enabled: true,
        ..StatWidgetConfig::default()
    });
    state.stats = StatGrid::new(&state.config.widgets, &state.widget_icon_resolver);
    assert_eq!(state.next_refresh_delay(Instant::now()), None);
}
