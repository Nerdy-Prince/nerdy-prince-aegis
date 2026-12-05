//! DST-aware timezone offset alignment.
//!
//! The dashboard can honestly compare the machine's UTC offset with the selected exit
//! region. Actual clock drift requires an NTP probe (Feature 2), so `drift_measured`
//! stays `false` until that exists.

use chrono::{DateTime, Offset, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::CoreError;

/// Comparison between the local system offset and the target region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClockAlignment {
    /// Local UTC offset in minutes.
    pub local_offset_minutes: i32,
    /// Target region UTC offset in minutes at the same instant.
    pub target_offset_minutes: i32,
    /// `local - target`; zero means the offsets agree.
    pub offset_delta_minutes: i32,
    /// True when the offsets agree exactly.
    pub aligned: bool,
    /// False until a real clock probe is implemented.
    pub drift_measured: bool,
}

/// Compute alignment for a given local offset and target IANA timezone.
///
/// # Errors
///
/// Returns [`CoreError::Validation`] when the timezone identifier is unknown.
pub fn compute(
    local_offset_minutes: i32,
    target_timezone: &str,
    at: DateTime<Utc>,
) -> Result<ClockAlignment, CoreError> {
    let timezone: chrono_tz::Tz = target_timezone.parse().map_err(|_| {
        CoreError::validation(format!("Unknown timezone identifier: {target_timezone}"))
    })?;

    let target_offset_minutes = at.with_timezone(&timezone).offset().fix().local_minus_utc() / 60;
    let delta = local_offset_minutes - target_offset_minutes;

    Ok(ClockAlignment {
        local_offset_minutes,
        target_offset_minutes,
        offset_delta_minutes: delta,
        aligned: delta == 0,
        drift_measured: false,
    })
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn utc(year: i32, month: u32, day: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, month, day, 12, 0, 0)
            .single()
            .expect("valid fixture time")
    }

    #[test]
    fn respects_dst_for_amsterdam() {
        let winter = compute(60, "Europe/Amsterdam", utc(2026, 1, 15)).expect("winter");
        assert_eq!(winter.target_offset_minutes, 60);
        assert!(winter.aligned);

        let summer = compute(60, "Europe/Amsterdam", utc(2026, 7, 15)).expect("summer");
        assert_eq!(summer.target_offset_minutes, 120);
        assert_eq!(summer.offset_delta_minutes, -60);
        assert!(!summer.aligned);
    }

    #[test]
    fn handles_negative_offsets() {
        let winter = compute(60, "America/New_York", utc(2026, 1, 15)).expect("winter");
        assert_eq!(winter.target_offset_minutes, -300);
        assert_eq!(winter.offset_delta_minutes, 360);
    }

    #[test]
    fn rejects_unknown_timezones() {
        let result = compute(0, "Mars/Olympus", utc(2026, 1, 15));
        assert!(matches!(result, Err(CoreError::Validation(_))));
    }
}
