use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};

use super::super::errors::PeriodError;

/// Period value object representing a billing month [start, end]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Period {
    start: Date,
    end: Date,
}

impl Period {
    /// Creates a new Period, validating that start <= end
    pub fn new(start: Date, end: Date) -> Result<Self, PeriodError> {
        if start > end {
            return Err(PeriodError::StartAfterEnd { start, end });
        }
        Ok(Self { start, end })
    }

    /// Creates a Period for a specific year/month (1-12)
    pub fn from_year_month(year: i32, month: u8) -> Result<Self, PeriodError> {
        if !(1..=12).contains(&month) {
            return Err(PeriodError::InvalidMonth { month });
        }

        let start = Date::from_calendar_date(year, month.try_into().unwrap(), 1)
            .map_err(|_| PeriodError::InvalidDate { year, month })?;

        // Last day of month
        let next_month = if month == 12 { 1 } else { month + 1 };
        let next_year = if month == 12 { year + 1 } else { year };
        let end = Date::from_calendar_date(next_year, next_month.try_into().unwrap(), 1)
            .map_err(|_| PeriodError::InvalidDate {
                year: next_year,
                month: next_month,
            })?
            .previous_day()
            .ok_or(PeriodError::InvalidDate { year, month })?;

        Ok(Self { start, end })
    }

    /// Creates a Period for the current month (UTC)
    pub fn current_month() -> Self {
        let now = OffsetDateTime::now_utc().date();
        Self::from_year_month(now.year(), now.month() as u8).unwrap()
    }

    pub fn start(&self) -> Date {
        self.start
    }

    pub fn end(&self) -> Date {
        self.end
    }

    /// Checks if a date falls within this period
    pub fn contains(&self, date: Date) -> bool {
        date >= self.start && date <= self.end
    }

    /// Returns the next period (month)
    pub fn next(&self) -> Self {
        let (next_year, next_month) = if self.start.month() == time::Month::December {
            (self.start.year() + 1, 1)
        } else {
            (self.start.year(), self.start.month() as u8 + 1)
        };
        Self::from_year_month(next_year, next_month).unwrap()
    }

    /// Returns the previous period (month)
    pub fn previous(&self) -> Self {
        let (prev_year, prev_month) = if self.start.month() == time::Month::January {
            (self.start.year() - 1, 12)
        } else {
            (self.start.year(), self.start.month() as u8 - 1)
        };
        Self::from_year_month(prev_year, prev_month).unwrap()
    }
}

impl fmt::Display for Period {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.start.year(), self.start.month())
    }
}

impl FromStr for Period {
    type Err = PeriodError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // Parse "YYYY-MM" format
        let parts: Vec<&str> = s.split('-').collect();
        if parts.len() != 2 {
            return Err(PeriodError::InvalidFormat);
        }
        let year = parts[0]
            .parse::<i32>()
            .map_err(|_| PeriodError::InvalidFormat)?;
        let month = parts[1]
            .parse::<u8>()
            .map_err(|_| PeriodError::InvalidFormat)?;
        Self::from_year_month(year, month)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Month;

    #[test]
    fn period_from_year_month() {
        let period = Period::from_year_month(2025, 1).unwrap();
        assert_eq!(
            period.start(),
            Date::from_calendar_date(2025, Month::January, 1).unwrap()
        );
        assert_eq!(
            period.end(),
            Date::from_calendar_date(2025, Month::January, 31).unwrap()
        );
    }

    #[test]
    fn period_february_leap_year() {
        let period = Period::from_year_month(2024, 2).unwrap(); // 2024 is leap year
        assert_eq!(period.end().day(), 29);
    }

    #[test]
    fn period_february_non_leap() {
        let period = Period::from_year_month(2025, 2).unwrap();
        assert_eq!(period.end().day(), 28);
    }

    #[test]
    fn period_contains() {
        let period = Period::from_year_month(2025, 1).unwrap();
        assert!(period.contains(Date::from_calendar_date(2025, Month::January, 15).unwrap()));
        assert!(!period.contains(Date::from_calendar_date(2025, Month::February, 1).unwrap()));
    }

    #[test]
    fn period_next_previous() {
        let period = Period::from_year_month(2025, 1).unwrap();
        let next = period.next();
        assert_eq!(next.start().month(), Month::February);

        let prev = period.previous();
        assert_eq!(prev.start().month(), Month::December);
        assert_eq!(prev.start().year(), 2024);
    }

    #[test]
    fn period_from_str() {
        let period: Period = "2025-01".parse().unwrap();
        assert_eq!(period.start().year(), 2025);
        assert_eq!(period.start().month(), Month::January);
    }
}
