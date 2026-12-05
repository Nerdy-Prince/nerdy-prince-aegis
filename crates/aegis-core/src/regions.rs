//! Supported exit-region profiles.
//!
//! Offsets are computed at request time so daylight-saving transitions are respected.

use chrono::{Offset, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Default region used before the user chooses one.
pub const DEFAULT_REGION: &str = "nl";

/// A selectable exit region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RegionProfile {
    /// Two-letter lowercase identifier.
    pub code: String,
    /// Country label.
    pub label: String,
    /// Representative city.
    pub city: String,
    /// IANA timezone identifier.
    pub timezone: String,
    /// Current UTC offset in minutes, including DST.
    pub utc_offset_minutes: i32,
}

struct Seed {
    code: &'static str,
    label: &'static str,
    city: &'static str,
    timezone: &'static str,
}

const SEEDS: &[Seed] = &[
    Seed {
        code: "nl",
        label: "Netherlands",
        city: "Amsterdam",
        timezone: "Europe/Amsterdam",
    },
    Seed {
        code: "de",
        label: "Germany",
        city: "Frankfurt",
        timezone: "Europe/Berlin",
    },
    Seed {
        code: "gb",
        label: "United Kingdom",
        city: "London",
        timezone: "Europe/London",
    },
    Seed {
        code: "us",
        label: "United States",
        city: "New York",
        timezone: "America/New_York",
    },
    Seed {
        code: "tr",
        label: "Türkiye",
        city: "Istanbul",
        timezone: "Europe/Istanbul",
    },
    Seed {
        code: "ae",
        label: "United Arab Emirates",
        city: "Dubai",
        timezone: "Asia/Dubai",
    },
    Seed {
        code: "sg",
        label: "Singapore",
        city: "Singapore",
        timezone: "Asia/Singapore",
    },
    Seed {
        code: "jp",
        label: "Japan",
        city: "Tokyo",
        timezone: "Asia/Tokyo",
    },
];

/// Return every supported region with its current offset.
#[must_use]
pub fn all() -> Vec<RegionProfile> {
    SEEDS
        .iter()
        .map(|seed| {
            let timezone: chrono_tz::Tz = seed
                .timezone
                .parse()
                .expect("static region timezones are valid IANA identifiers");
            let offset = Utc::now()
                .with_timezone(&timezone)
                .offset()
                .fix()
                .local_minus_utc()
                / 60;

            RegionProfile {
                code: seed.code.to_owned(),
                label: seed.label.to_owned(),
                city: seed.city.to_owned(),
                timezone: seed.timezone.to_owned(),
                utc_offset_minutes: offset,
            }
        })
        .collect()
}

/// Find a region by its identifier.
#[must_use]
pub fn find(code: &str) -> Option<RegionProfile> {
    all().into_iter().find(|region| region.code == code)
}

/// Format an offset for display, e.g. `UTC+01:00`.
#[must_use]
pub fn format_offset(minutes: i32) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let absolute = minutes.unsigned_abs();
    format!("UTC{sign}{:02}:{:02}", absolute / 60, absolute % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_region_has_a_valid_timezone_and_unique_code() {
        let regions = crate::regions::all();
        assert!(regions.len() >= 4);
        for region in &regions {
            assert!(region.timezone.parse::<chrono_tz::Tz>().is_ok());
        }

        let mut codes: Vec<_> = regions.iter().map(|region| region.code.clone()).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), regions.len());
    }

    #[test]
    fn default_region_is_available() {
        assert!(crate::regions::find(DEFAULT_REGION).is_some());
        assert!(crate::regions::find("xx").is_none());
    }

    #[test]
    fn formats_offsets() {
        assert_eq!(format_offset(60), "UTC+01:00");
        assert_eq!(format_offset(-300), "UTC-05:00");
        assert_eq!(format_offset(0), "UTC+00:00");
    }
}
