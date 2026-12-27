//! Battery reader helpers for builtin stats
//!
//! Keeps `power_supply` parsing isolated so the main builtin stats logic stays
//! focused on selection and state handling

use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::ui::widgets::stats) enum BatteryState {
    #[default]
    Neutral,
    Charging,
    Discharging,
}

#[derive(Default)]
pub(super) struct BatteryReading {
    pub(super) level: Option<String>,
    pub(super) state: BatteryState,
}

pub(super) fn read_battery() -> BatteryReading {
    read_battery_from(Path::new("/sys/class/power_supply"))
}

fn read_battery_from(root: &Path) -> BatteryReading {
    let Ok(entries) = fs::read_dir(root) else {
        return BatteryReading::default();
    };
    let mut charging = false;
    let mut discharging = false;
    // Accumulate in a wider type so scaling a full u64 reading by 100 stays exact
    let mut totals = [(0_u128, 0_u128); 2];
    let mut capacity_sum = 0;
    let mut count = 0;
    let mut capacity_only = false;

    for entry in entries.flatten() {
        let path = entry.path();
        // A Bluetooth mouse can also appear here, but it cannot power the host
        let text = |key| fs::read_to_string(path.join(key)).ok();
        let value = |key| text(key)?.trim().parse::<u64>().ok().map(u128::from);
        if text("type").is_none_or(|v| v.trim() != "Battery")
            || text("scope").is_some_and(|v| v.trim() == "Device")
            || value("present") == Some(0)
        {
            continue;
        }

        // Some drivers report direction without exposing capacity
        match text("status").as_deref().map(str::trim) {
            Some("Charging") => charging = true,
            Some("Discharging") => discharging = true,
            _ => {}
        }

        // Prefer energy and keep charge separate since their units cannot be added
        let sample = [("energy_now", "energy_full"), ("charge_now", "charge_full")]
            .into_iter()
            .enumerate()
            .find_map(|(unit, (current, max))| {
                let now = value(current)?;
                let full = value(max)?;
                (full > 0).then_some((unit, now.min(full), full))
            });
        let capacity = value("capacity");
        if let Some((unit, now, full)) = sample {
            totals[unit].0 += now;
            totals[unit].1 += full;
            capacity_sum += capacity.unwrap_or_else(|| percent(now, full)).min(100);
        } else if let Some(capacity) = capacity {
            capacity_only = true;
            capacity_sum += capacity.min(100);
        } else {
            continue;
        }
        count += 1;
    }

    // Opposing pack directions do not establish net power flow
    let state = match (charging, discharging) {
        (true, false) => BatteryState::Charging,
        (false, true) => BatteryState::Discharging,
        _ => BatteryState::Neutral,
    };
    if count == 0 {
        return BatteryReading { level: None, state };
    }
    // Weight comparable packs by size, otherwise give each readable pack one vote
    let level = match totals {
        [(now, full), (_, 0)] | [(_, 0), (now, full)] if !capacity_only => percent(now, full),
        _ => (capacity_sum + count / 2) / count,
    };
    BatteryReading {
        level: Some(format!("{level}%")),
        state,
    }
}

const fn percent(now: u128, full: u128) -> u128 {
    (now * 100 + full / 2) / full
}

#[cfg(test)]
#[path = "tests/battery.rs"]
mod tests;
