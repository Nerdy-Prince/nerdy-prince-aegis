//! Home-country awareness for discrimination-aware leak alarms.
//!
//! A user under network discrimination is usually physically inside a country they do
//! not want their traffic tied to. They can mark that country as their **home country**;
//! any probe that still points back at it is then treated as its own, higher-severity
//! alarm — separate from the ordinary leak checks.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A country a user may be physically located in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CountryProfile {
    /// ISO 3166-1 alpha-2 code, uppercase (for example `IR`).
    pub code: String,
    /// Country name.
    pub name: String,
    /// Flag emoji derived from the code.
    pub flag: String,
}

struct Seed {
    code: &'static str,
    name: &'static str,
}

// A focused but broad list: the jurisdictions users most often need to hide from, plus the
// common transit and diaspora countries they may actually be sitting in. Flag emoji are
// derived from the code, so this stays a plain data table.
#[rustfmt::skip]
const SEEDS: &[Seed] = &[
    Seed { code: "IR", name: "Iran" },
    Seed { code: "CN", name: "China" },
    Seed { code: "RU", name: "Russia" },
    Seed { code: "KP", name: "North Korea" },
    Seed { code: "SY", name: "Syria" },
    Seed { code: "CU", name: "Cuba" },
    Seed { code: "BY", name: "Belarus" },
    Seed { code: "VE", name: "Venezuela" },
    Seed { code: "SD", name: "Sudan" },
    Seed { code: "MM", name: "Myanmar" },
    Seed { code: "AF", name: "Afghanistan" },
    Seed { code: "TM", name: "Turkmenistan" },
    Seed { code: "LY", name: "Libya" },
    Seed { code: "SO", name: "Somalia" },
    Seed { code: "YE", name: "Yemen" },
    Seed { code: "ER", name: "Eritrea" },
    Seed { code: "ZW", name: "Zimbabwe" },
    Seed { code: "PK", name: "Pakistan" },
    Seed { code: "LB", name: "Lebanon" },
    Seed { code: "IQ", name: "Iraq" },
    Seed { code: "PS", name: "Palestine" },
    Seed { code: "HT", name: "Haiti" },
    Seed { code: "NI", name: "Nicaragua" },
    Seed { code: "TR", name: "Türkiye" },
    Seed { code: "AE", name: "United Arab Emirates" },
    Seed { code: "QA", name: "Qatar" },
    Seed { code: "SA", name: "Saudi Arabia" },
    Seed { code: "KW", name: "Kuwait" },
    Seed { code: "OM", name: "Oman" },
    Seed { code: "BH", name: "Bahrain" },
    Seed { code: "JO", name: "Jordan" },
    Seed { code: "IL", name: "Israel" },
    Seed { code: "EG", name: "Egypt" },
    Seed { code: "DZ", name: "Algeria" },
    Seed { code: "MA", name: "Morocco" },
    Seed { code: "TN", name: "Tunisia" },
    Seed { code: "IN", name: "India" },
    Seed { code: "BD", name: "Bangladesh" },
    Seed { code: "ID", name: "Indonesia" },
    Seed { code: "MY", name: "Malaysia" },
    Seed { code: "SG", name: "Singapore" },
    Seed { code: "TH", name: "Thailand" },
    Seed { code: "VN", name: "Vietnam" },
    Seed { code: "PH", name: "Philippines" },
    Seed { code: "KZ", name: "Kazakhstan" },
    Seed { code: "UZ", name: "Uzbekistan" },
    Seed { code: "AZ", name: "Azerbaijan" },
    Seed { code: "AM", name: "Armenia" },
    Seed { code: "GE", name: "Georgia" },
    Seed { code: "NP", name: "Nepal" },
    Seed { code: "LK", name: "Sri Lanka" },
    Seed { code: "DE", name: "Germany" },
    Seed { code: "FR", name: "France" },
    Seed { code: "GB", name: "United Kingdom" },
    Seed { code: "NL", name: "Netherlands" },
    Seed { code: "SE", name: "Sweden" },
    Seed { code: "NO", name: "Norway" },
    Seed { code: "DK", name: "Denmark" },
    Seed { code: "FI", name: "Finland" },
    Seed { code: "CA", name: "Canada" },
    Seed { code: "US", name: "United States" },
    Seed { code: "AU", name: "Australia" },
    Seed { code: "AT", name: "Austria" },
    Seed { code: "CH", name: "Switzerland" },
    Seed { code: "BE", name: "Belgium" },
    Seed { code: "IT", name: "Italy" },
    Seed { code: "ES", name: "Spain" },
    Seed { code: "PT", name: "Portugal" },
    Seed { code: "GR", name: "Greece" },
    Seed { code: "PL", name: "Poland" },
    Seed { code: "CZ", name: "Czechia" },
    Seed { code: "IE", name: "Ireland" },
    Seed { code: "NZ", name: "New Zealand" },
];

/// The flag emoji for a two-letter ISO code, built from regional indicator symbols.
///
/// Returns an empty string when the code is not two ASCII letters.
#[must_use]
pub fn flag(code: &str) -> String {
    let code = code.trim().to_ascii_uppercase();
    if code.len() != 2 || !code.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return String::new();
    }
    code.bytes()
        .filter_map(|byte| char::from_u32(0x1F1E6 + u32::from(byte - b'A')))
        .collect()
}

/// Every selectable home country, with flags.
#[must_use]
pub fn all() -> Vec<CountryProfile> {
    SEEDS
        .iter()
        .map(|seed| CountryProfile {
            code: seed.code.to_owned(),
            name: seed.name.to_owned(),
            flag: flag(seed.code),
        })
        .collect()
}

/// Find a country by its two-letter code (case-insensitive).
#[must_use]
pub fn find(code: &str) -> Option<CountryProfile> {
    let wanted = code.trim().to_ascii_uppercase();
    all().into_iter().find(|country| country.code == wanted)
}

/// Format a country as `🇮🇷 Iran (IR)` for display.
#[must_use]
pub fn label(country: &CountryProfile) -> String {
    if country.flag.is_empty() {
        format!("{} ({})", country.name, country.code)
    } else {
        format!("{} {} ({})", country.flag, country.name, country.code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_are_two_regional_indicators() {
        assert_eq!(flag("IR"), "🇮🇷");
        assert_eq!(flag("ir"), "🇮🇷");
        assert_eq!(flag("US"), "🇺🇸");
        assert_eq!(flag(""), "");
        assert_eq!(flag("X"), "");
        assert_eq!(flag("1R"), "");
    }

    #[test]
    fn iran_is_selectable_and_labelled() {
        let iran = find("ir").expect("iran");
        assert_eq!(iran.name, "Iran");
        assert_eq!(iran.code, "IR");
        assert_eq!(label(&iran), "🇮🇷 Iran (IR)");
    }

    #[test]
    fn codes_are_unique_and_valid() {
        let countries = all();
        assert!(countries.len() >= 40);
        let mut codes: Vec<_> = countries.iter().map(|c| c.code.clone()).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), countries.len());
        assert!(countries.iter().all(|c| c.flag.chars().count() == 2));
    }
}
