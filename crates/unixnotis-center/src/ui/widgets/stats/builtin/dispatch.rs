//! Built-in reader dispatch and stateful sample formatting

use super::model::{BuiltinStat, BuiltinStatKind, BuiltinState};
use super::worker::BuiltinSample;
use super::{
    battery::read_battery, cpu::read_cpu_sample, load::read_loadavg, memory::read_memory,
    network::read_network,
};

impl BuiltinSample {
    pub(in crate::ui::widgets::stats) fn read(mut stat: BuiltinStat) -> Self {
        let mut battery = None;
        let value = match &mut stat.kind {
            BuiltinStatKind::Cpu => stat.read_cpu(),
            BuiltinStatKind::Memory => read_memory(),
            BuiltinStatKind::Load => read_loadavg(),
            BuiltinStatKind::Battery => {
                let reading = read_battery();
                battery = Some(reading.state);
                reading.level
            }
            BuiltinStatKind::Network { iface } => read_network(&mut stat.state, iface),
        };
        Self {
            stat,
            value,
            battery,
        }
    }
}

impl BuiltinStat {
    fn read_cpu(&mut self) -> Option<String> {
        let (total, idle) = read_cpu_sample()?;
        let usage = match &mut self.state {
            BuiltinState::Cpu {
                last_total,
                last_idle,
            } => {
                let usage = if *last_total > 0 && total > *last_total {
                    // Delta-based usage avoids spikes when the counter wraps
                    let delta_total = total - *last_total;
                    let delta_idle = idle.saturating_sub(*last_idle);
                    100.0 * (delta_total.saturating_sub(delta_idle)) as f64 / delta_total as f64
                } else if total > 0 {
                    // The first read falls back to absolute usage
                    100.0 * (total.saturating_sub(idle)) as f64 / total as f64
                } else {
                    0.0
                };
                // Updated counters become the baseline for the next delta
                *last_total = total;
                *last_idle = idle;
                usage
            }
            _ => 0.0,
        };
        Some(format!("{:.0}%", usage.clamp(0.0, 100.0)))
    }
}
