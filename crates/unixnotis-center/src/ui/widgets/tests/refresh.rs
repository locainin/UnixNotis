use super::{next_refresh_generation, RefreshGate};
use std::cell::Cell;

#[test]
fn refresh_generation_increments_and_records_the_next_value() {
    let generation = Cell::new(41);

    assert_eq!(next_refresh_generation(&generation), 42);
    assert_eq!(generation.get(), 42);
}

#[test]
fn refresh_generation_wraps_without_panicking() {
    let generation = Cell::new(u64::MAX);

    assert_eq!(next_refresh_generation(&generation), 0);
    assert_eq!(generation.get(), 0);
}

#[test]
fn peer_requests_coalesce_into_one_trailing_refresh() {
    let gate = RefreshGate::default();
    let peer = gate.clone();

    assert!(!gate.is_in_flight());
    assert!(gate.begin_or_queue());
    assert!(peer.is_in_flight());
    assert!(!peer.begin_or_queue());
    assert!(!peer.begin_or_queue());
    assert!(gate.finish());
    assert!(!peer.is_in_flight());

    // A trailing refresh with no further requests should release the gate
    assert!(peer.begin_or_queue());
    assert!(!gate.finish());
    assert!(!gate.is_in_flight());
}

#[test]
fn trailing_refresh_can_queue_another_burst() {
    let gate = RefreshGate::default();
    for _ in 0..2 {
        assert!(gate.begin_or_queue());
        assert!(!gate.begin_or_queue());
        assert!(gate.finish());
    }
}
