//! Minimal, dependency-free naive date-time handling.
//!
//! The core engine deliberately avoids pulling in a date/time crate: itineraries only need
//! naive local timestamps (no timezones) so that duration spans can be derived, including
//! across midnight for overnight travel. Values are stored and exchanged as
//! `YYYY-MM-DDTHH:MM` strings (a subset of RFC 3339) so they serialize trivially with serde
//! and remain human readable in exported JSON/CSV.

use std::fmt;

/// A naive (timezone-free) local date and time, minute resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NaiveDateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid timestamp: {}", self.0)
    }
}

impl std::error::Error for ParseError {}

impl NaiveDateTime {
    /// Parses a timestamp in `YYYY-MM-DDTHH:MM` (optionally with `:SS` seconds, which are
    /// ignored) format.
    pub fn parse(s: &str) -> Result<Self, ParseError> {
        let s = s.trim();
        let (date_part, time_part) = s
            .split_once('T')
            .or_else(|| s.split_once(' '))
            .ok_or_else(|| ParseError(s.to_string()))?;

        let mut date_fields = date_part.split('-');
        let year = date_fields
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .ok_or_else(|| ParseError(s.to_string()))?;
        let month = date_fields
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .ok_or_else(|| ParseError(s.to_string()))?;
        let day = date_fields
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .ok_or_else(|| ParseError(s.to_string()))?;

        let mut time_fields = time_part.split(':');
        let hour = time_fields
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .ok_or_else(|| ParseError(s.to_string()))?;
        let minute = time_fields
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .ok_or_else(|| ParseError(s.to_string()))?;

        if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
            return Err(ParseError(s.to_string()));
        }

        Ok(NaiveDateTime {
            year,
            month,
            day,
            hour,
            minute,
        })
    }

    /// Days since the civil epoch 0000-03-01, using Howard Hinnant's `days_from_civil`
    /// algorithm. This correctly handles the Gregorian leap-year rule without needing a
    /// calendar/timezone library.
    fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400; // [0, 399]
        let mp = (m + 9) % 12; // [0, 11]
        let doy = (153 * mp + 2) / 5 + d - 1; // [0, 365]
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
        era * 146097 + doe - 719468
    }

    /// Total minutes since an arbitrary fixed epoch. Only differences between two values are
    /// meaningful.
    pub fn total_minutes(&self) -> i64 {
        let days = Self::days_from_civil(self.year as i64, self.month as i64, self.day as i64);
        days * 24 * 60 + self.hour as i64 * 60 + self.minute as i64
    }

    /// Signed difference `self - other`, in hours.
    pub fn hours_since(&self, other: &NaiveDateTime) -> f64 {
        (self.total_minutes() - other.total_minutes()) as f64 / 60.0
    }
}

impl fmt::Display for NaiveDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02}T{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_timestamp() {
        let dt = NaiveDateTime::parse("2026-03-05T14:30").unwrap();
        assert_eq!(
            dt,
            NaiveDateTime {
                year: 2026,
                month: 3,
                day: 5,
                hour: 14,
                minute: 30
            }
        );
    }

    #[test]
    fn rejects_malformed_timestamp() {
        assert!(NaiveDateTime::parse("not-a-date").is_err());
        assert!(NaiveDateTime::parse("2026-13-05T14:30").is_err());
        assert!(NaiveDateTime::parse("2026-03-05T25:30").is_err());
    }

    #[test]
    fn computes_overnight_span_hours() {
        let dep = NaiveDateTime::parse("2026-03-05T23:30").unwrap();
        let arr = NaiveDateTime::parse("2026-03-06T06:15").unwrap();
        assert!((arr.hours_since(&dep) - 6.75).abs() < 1e-9);
    }

    #[test]
    fn handles_leap_year_boundary() {
        let dep = NaiveDateTime::parse("2024-02-28T23:00").unwrap();
        let arr = NaiveDateTime::parse("2024-03-01T01:00").unwrap();
        // 2024 is a leap year, so Feb has 29 days: 23:00 Feb28 -> 01:00 Mar1 is 26 hours.
        assert!((arr.hours_since(&dep) - 26.0).abs() < 1e-9);
    }
}
