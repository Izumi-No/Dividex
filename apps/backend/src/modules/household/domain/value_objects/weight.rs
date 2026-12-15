use std::fmt;
use std::str::FromStr;

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::super::errors::WeightError;

/// Weight value object representing basis points (0-10000)
/// Used for proportional splitting
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Weight(u32);

impl Weight {
    pub const MIN: u32 = 0;
    pub const MAX: u32 = 10_000;

    /// Creates Weight from basis points (0-10000)
    pub fn from_basis_points(bps: u32) -> Result<Self, WeightError> {
        if bps > Self::MAX {
            return Err(WeightError::ExceedsMaximum {
                max: Self::MAX,
                given: bps,
            });
        }
        Ok(Self(bps))
    }

    /// Creates Weight from percentage (0.0-100.0)
    pub fn from_percentage(pct: f64) -> Result<Self, WeightError> {
        if !(0.0..=100.0).contains(&pct) {
            return Err(WeightError::InvalidPercentage { given: pct });
        }
        let bps = (pct * 100.0).round() as u32;
        Self::from_basis_points(bps)
    }

    /// Returns the basis points value
    pub fn basis_points(&self) -> u32 {
        self.0
    }

    /// Returns as Decimal for calculations (0.0-1.0)
    pub fn as_decimal(&self) -> Decimal {
        Decimal::from(self.0) / Decimal::from(10_000)
    }

    /// Returns as percentage (0.0-100.0)
    pub fn as_percentage(&self) -> f64 {
        self.0 as f64 / 100.0
    }
}

impl fmt::Display for Weight {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}%", self.as_percentage())
    }
}

impl FromStr for Weight {
    type Err = WeightError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let cleaned = s.replace(['%', ' '], "");
        let pct = cleaned
            .parse::<f64>()
            .map_err(|_| WeightError::InvalidFormat)?;
        Self::from_percentage(pct)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weight_from_basis_points() {
        let w = Weight::from_basis_points(5000).unwrap();
        assert_eq!(w.basis_points(), 5000);
        assert_eq!(w.as_decimal(), Decimal::from(5000) / Decimal::from(10000));
    }

    #[test]
    fn weight_from_percentage() {
        let w = Weight::from_percentage(50.0).unwrap();
        assert_eq!(w.basis_points(), 5000);
    }

    #[test]
    fn weight_exceeds_max_fails() {
        assert!(Weight::from_basis_points(10001).is_err());
    }

    #[test]
    fn weight_invalid_percentage_fails() {
        assert!(Weight::from_percentage(150.0).is_err());
        assert!(Weight::from_percentage(-10.0).is_err());
    }
}
