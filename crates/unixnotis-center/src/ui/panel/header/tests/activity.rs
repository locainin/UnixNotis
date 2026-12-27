use super::*;

#[test]
fn histogram_keeps_edges_and_ignores_missing_times() {
    let data = Histogram::new(&[0, 1, 61, 62, 1200], None);
    assert_eq!(data.counts.iter().sum::<usize>(), 4);
    assert_eq!(data.counts[0], 1);
    assert_eq!(data.counts[1], 2);
    assert_eq!(data.counts[BINS - 1], 1);
    assert_eq!(Histogram::new(&[], None).counts, [0; BINS]);
}

#[test]
fn pinned_bins_do_not_shift_on_arrival() {
    let data = Histogram::new(&[499, 500], None);
    let pinned = Histogram::new(&[499, 500, 99999], Some(data.range.clone()));
    assert_eq!(data.counts, pinned.counts);
    assert_eq!(data.range, pinned.range);
}

#[gtk::test]
fn bar_selects_an_exact_range_and_reset_clears_it() {
    let strip = Activity::new();
    let (tx, rx) = async_channel::bounded(4);
    strip.connect(&tx);
    strip.refresh([1200, 1201].into_iter());
    strip.bars[BINS - 1].0.emit_clicked();
    assert!(matches!(rx.try_recv(),Ok(UiEvent::TimeSlice(Some(r))) if r == (1142..1202)));
    strip.refresh([1200, 1201, 1800].into_iter());
    assert!(strip.reset.get_visible());
    strip.reset.emit_clicked();
    assert!(matches!(rx.try_recv(), Ok(UiEvent::TimeSlice(None))));
}

#[gtk::test]
fn empty_graph_collapses_without_stranding_a_filter() {
    let strip = Activity::new();
    let (tx, _rx) = async_channel::bounded(4);
    strip.connect(&tx);
    strip.refresh(std::iter::empty());
    assert!(!strip.root.get_visible());
    strip.refresh(std::iter::once(300));
    assert!(strip.root.get_visible());
    strip.bars[BINS - 1].0.emit_clicked();
    strip.refresh(std::iter::empty());
    assert!(strip.reset.get_visible() && strip.root.get_visible());
}
