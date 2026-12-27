//! Arrival histogram with a stable, half-open time filter across list updates

use crate::control::UiEvent;
use gtk::prelude::*;
use jiff::{tz::TimeZone, Timestamp};
use std::{cell::RefCell, ops::Range, rc::Rc};

const BINS: usize = 20;

#[derive(Default, PartialEq)]
struct Histogram {
    range: Range<i64>,
    counts: [usize; BINS],
}

impl Histogram {
    fn new(times: &[i64], pinned: Option<Range<i64>>) -> Self {
        // Ignore unknown times and leave room for exclusive upper bounds
        let valid = times
            .iter()
            .copied()
            .filter(|&t| (1..=253_402_300_799).contains(&t));
        let range = pinned.unwrap_or_else(|| {
            let first = valid.clone().min().unwrap_or(1);
            let last = valid.clone().max().unwrap_or(first);
            let width = ((last - first) / BINS as i64 + 1).max(60);
            // Short bursts occupy the most recent end of the strip
            last + 1 - width * BINS as i64..last + 1
        });
        let width = (range.end - range.start) / BINS as i64;
        let mut counts = [0; BINS];
        for time in valid.filter(|t| range.contains(t)) {
            counts[((time - range.start) / width) as usize] += 1;
        }
        Self { range, counts }
    }

    const fn bin(&self, index: usize) -> Range<i64> {
        let width = (self.range.end - self.range.start) / BINS as i64;
        let start = self.range.start + index as i64 * width;
        start..start + width
    }
}

fn interval(range: &Range<i64>) -> String {
    let format = if range.end - range.start >= 86400 {
        "%b %d %H:%M"
    } else {
        "%H:%M"
    };
    let zone = TimeZone::system();
    let label = |time| {
        Timestamp::from_second(time).map_or_else(
            |_| "—".to_owned(),
            |t| {
                t.to_zoned_datetime(zone.clone())
                    .strftime(format)
                    .to_string()
            },
        )
    };
    format!("{} – {}", label(range.start), label(range.end - 1))
}

#[derive(Default)]
struct State {
    histogram: Histogram,
    selected: Option<usize>,
    rendered_selection: Option<usize>,
}

pub(in crate::ui) struct Activity {
    pub(in crate::ui) root: gtk::Box,
    caption: gtk::Label,
    reset: gtk::Button,
    bars: Vec<(gtk::Button, gtk::Box)>,
    state: Rc<RefCell<State>>,
}

impl Activity {
    pub(in crate::ui) fn new() -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 5);
        root.add_css_class("arrival-strip");
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let caption = gtk::Label::new(None);
        caption.set_hexpand(true);
        caption.set_xalign(0.);
        caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let reset = gtk::Button::with_label("All times");
        reset.add_css_class("arrival-reset");
        line.append(&caption);
        line.append(&reset);
        root.append(&line);
        let graph = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        graph.set_homogeneous(true);
        let bars = (0..BINS)
            .map(|_| {
                let button = gtk::Button::new();
                button.add_css_class("arrival-bin");
                let bar = gtk::Box::new(gtk::Orientation::Vertical, 0);
                bar.set_valign(gtk::Align::End);
                bar.add_css_class("arrival-fill");
                button.set_child(Some(&bar));
                graph.append(&button);
                (button, bar)
            })
            .collect();
        root.append(&graph);
        Self {
            root,
            caption,
            reset,
            bars,
            state: Rc::default(),
        }
    }

    pub(in crate::ui) fn connect(&self, tx: &async_channel::Sender<UiEvent>) {
        // Only the small model is shared with signals, never the owning GTK tree
        for (index, button) in self
            .bars
            .iter()
            .enumerate()
            .map(|(i, (b, _))| (Some(i), b))
            .chain([(None, &self.reset)])
        {
            let state = self.state.clone();
            let tx = tx.clone();
            button.connect_clicked(move |_| {
                let mut model = state.borrow_mut();
                let next = index.filter(|i| Some(*i) != model.selected);
                let range = next.map(|i| model.histogram.bin(i));
                if tx.try_send(UiEvent::TimeSlice(range)).is_ok() {
                    model.selected = next;
                }
            });
        }
    }

    pub(in crate::ui) fn reset_selection(&self) {
        self.state.borrow_mut().selected = None;
    }

    pub(in crate::ui) fn refresh(&self, timestamps: impl Iterator<Item = i64>) {
        let mut state = self.state.borrow_mut();
        let pinned = state.selected.map(|_| state.histogram.range.clone());
        let times: Vec<_> = timestamps.collect();
        let data = Histogram::new(&times, pinned);
        let peak = data.counts.iter().copied().max().unwrap_or(0);
        let selected = state.selected;
        // Keep the reset reachable even if the last item in a pinned range disappears
        self.root.set_visible(peak != 0 || selected.is_some());
        if state.histogram == data && state.rendered_selection == selected {
            return;
        }
        state.rendered_selection = selected;
        let title = match selected {
            Some(i) => format!(
                "{}   /   {} selected",
                interval(&data.bin(i)),
                data.counts[i]
            ),
            None => format!("Arrivals   /   {}", interval(&data.range)),
        };
        self.caption.set_text(&title);
        self.reset.set_visible(selected.is_some());
        for (i, (button, bar)) in self.bars.iter().enumerate() {
            let count = data.counts[i];
            let active = selected == Some(i);
            let unit = if count == 1 {
                "notification"
            } else {
                "notifications"
            };
            let label = format!("{} · {count} {unit}", interval(&data.bin(i)));
            button.set_tooltip_text(Some(&label));
            button.update_property(&[gtk::accessible::Property::Label(&label)]);
            button.set_sensitive(count > 0 || active);
            if active {
                button.add_css_class("selected");
            } else {
                button.remove_css_class("selected");
            }
            // Square-root scaling keeps intermittent arrivals visible next to a burst
            let height = if count == 0 {
                3
            } else {
                7 + (25. * (count as f64 / peak as f64).sqrt()).round() as i32
            };
            bar.set_height_request(height);
        }
        state.histogram = data;
    }
}

#[cfg(test)]
#[path = "tests/activity.rs"]
mod tests;
