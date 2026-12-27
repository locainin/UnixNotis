//! Timed Do Not Disturb command value parsing and deadline resolution

use std::str::FromStr;

use anyhow::{anyhow, Result};
use jiff::{civil::Time, Timestamp, ZonedDateTime};
use unixnotis_core::time::local_deadline_after;

// Relative durations stay bounded so persisted deadlines remain operationally useful
const MAX_DND_DURATION_SECONDS: u64 = 365 * 24 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DndDuration {
    seconds: u64,
}

impl DndDuration {
    pub fn deadline(self) -> Result<i64> {
        // The daemon receives one absolute timestamp so restarts do not reset the duration
        Timestamp::now()
            .as_second()
            .checked_add_unsigned(self.seconds)
            .ok_or_else(|| anyhow!("DND duration exceeds the supported timestamp range"))
    }
}

impl FromStr for DndDuration {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim();
        // The final ASCII byte selects the only supported duration unit
        let Some(unit) = value.as_bytes().last().copied() else {
            return Err("duration cannot be empty".to_string());
        };
        let multiplier = match unit {
            b's' => 1,
            b'm' => 60,
            b'h' => 60 * 60,
            b'd' => 24 * 60 * 60,
            _ => return Err("duration must end in s, m, h, or d".to_string()),
        };
        // Supported suffixes are one-byte ASCII, so this boundary is always valid
        let digits = &value[..value.len() - 1];
        let amount = digits
            .parse::<u64>()
            .map_err(|_error| "duration must start with a positive integer".to_string())?;
        // Checked multiplication rejects large values before the policy bound is applied
        let seconds = amount
            .checked_mul(multiplier)
            .ok_or_else(|| "duration is too large".to_string())?;
        if seconds == 0 || seconds > MAX_DND_DURATION_SECONDS {
            return Err("duration must be between 1 second and 365 days".to_string());
        }
        Ok(Self { seconds })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DndClockTime {
    time: Time,
}

impl DndClockTime {
    pub fn deadline(self) -> Result<i64> {
        // Resolve against the machine timezone because HH:MM is a local wall-clock value
        let now = ZonedDateTime::now();
        let deadline = |date: jiff::civil::Date| {
            local_deadline_after(
                now.time_zone(),
                date.to_datetime(self.time),
                now.timestamp().as_second(),
            )
        };
        if let Some(today) = deadline(now.date()) {
            return Ok(today);
        }

        // A missing or elapsed occurrence today advances by one calendar day
        deadline(now.date().tomorrow()?)
            .ok_or_else(|| anyhow!("requested local time does not exist on the next calendar date"))
    }
}

impl FromStr for DndClockTime {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim();
        let bytes = value.as_bytes();
        // Exact width avoids accepting locale-specific or partly parsed clock forms
        if bytes.len() != 5
            || bytes[2] != b':'
            || !bytes[..2].iter().all(u8::is_ascii_digit)
            || !bytes[3..].iter().all(u8::is_ascii_digit)
        {
            return Err("time must use 24-hour HH:MM format".to_string());
        }
        let time = Time::strptime("%H:%M", value)
            .map_err(|_error| "time must use 24-hour HH:MM format".to_string())?;
        Ok(Self { time })
    }
}
