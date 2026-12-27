use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use unixnotis_core::CommandSpec;

use super::next_poll_in;
use crate::ui::widgets::command_runtime::backoff::{RefreshBackoff, INFLIGHT_REFRESH_RECHECK};
use crate::ui::widgets::command_runtime::watch::{start_command_watch, CommandWatch};
use crate::ui::widgets::refresh::RefreshGate;

#[test]
fn polling_without_a_watch_starts_at_the_minimum_deadline() {
    let watch = RefCell::<Option<CommandWatch>>::new(None);
    let gate = RefreshGate::default();
    let backoff = Rc::new(RefCell::new(RefreshBackoff::default()));

    assert_eq!(
        next_poll_in(
            &watch,
            &gate,
            &backoff,
            Instant::now(),
            Duration::from_secs(5),
        ),
        Some(Duration::from_millis(1))
    );
}

#[test]
fn polling_uses_the_inflight_health_check_while_refresh_is_running() {
    let watch = RefCell::<Option<CommandWatch>>::new(None);
    let gate = RefreshGate::default();
    let backoff = Rc::new(RefCell::new(RefreshBackoff::default()));
    assert!(gate.begin_or_queue());

    assert_eq!(
        next_poll_in(
            &watch,
            &gate,
            &backoff,
            Instant::now(),
            Duration::from_secs(5),
        ),
        Some(INFLIGHT_REFRESH_RECHECK)
    );
}

#[test]
fn polling_uses_the_recorded_backoff_deadline() {
    let watch = RefCell::<Option<CommandWatch>>::new(None);
    let gate = RefreshGate::default();
    let backoff = Rc::new(RefCell::new(RefreshBackoff::default()));
    let now = Instant::now();
    backoff
        .borrow_mut()
        .note_success(now, Duration::from_secs(5), true);

    assert_eq!(
        next_poll_in(&watch, &gate, &backoff, now, Duration::from_secs(1)),
        Some(Duration::from_secs(5))
    );
}

#[gtk::test]
fn active_watch_suppresses_polling_until_it_exits() {
    crate::test_support::configure_command_test_root();
    let (events, _receiver) = async_channel::bounded(1);
    let watch = start_command_watch(&CommandSpec::direct("sleep", ["2"]), &events, || {})
        .expect("watch should start");
    let watch = RefCell::new(Some(watch));
    let gate = RefreshGate::default();
    let backoff = Rc::new(RefCell::new(RefreshBackoff::default()));

    assert_eq!(
        next_poll_in(
            &watch,
            &gate,
            &backoff,
            Instant::now(),
            Duration::from_secs(5),
        ),
        None
    );
}
