use std::fmt;
use std::ops::{Add, Div, Mul, Sub};
use std::str::FromStr;

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};

use super::super::errors::MoneyError;
use super::weight::Weight;

/// Money value object representing Brazilian Real in cents (BRL centavos)
/// Uses rust_decimal for precise arithmetic
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Money(i64);

impl Money {
    pub const ZERO: Money = Money(0);
    pub const ONE_REAL: Money = Money(100);

    /// Creates Money from centavos (cents)
    pub fn from_cents(cents: i64) -> Self {
        Self(cents)
    }

    /// Creates Money from reais (with decimal precision)
    pub fn from_reais(reais: Decimal) -> Result<Self, MoneyError> {
        let cents = (reais * Decimal::from(100))
            .round_dp(0)
            .to_i64()
            .ok_or(MoneyError::Overflow)?;
        Ok(Self(cents))
    }

    /// Returns the value in centavos
    pub fn cents(&self) -> i64 {
        self.0
    }

    /// Returns the value in reais as Decimal
    pub fn reais(&self) -> Decimal {
        Decimal::from(self.0) / Decimal::from(100)
    }

    /// Checked addition
    pub fn checked_add(self, other: Money) -> Option<Money> {
        self.0.checked_add(other.0).map(Money)
    }

    /// Checked subtraction
    pub fn checked_sub(self, other: Money) -> Option<Money> {
        self.0.checked_sub(other.0).map(Money)
    }

    /// Fallible addition (use `+` operator for infallible version that panics on overflow)
    #[allow(clippy::should_implement_trait)]
    pub fn add(self, other: Money) -> Result<Money, MoneyError> {
        self.checked_add(other).ok_or(MoneyError::Overflow)
    }

    /// Fallible multiplication by a decimal factor (use `*` operator for infallible version that panics on overflow)
    #[allow(clippy::should_implement_trait)]
    pub fn mul(self, factor: Decimal) -> Result<Money, MoneyError> {
        self.checked_mul(factor).ok_or(MoneyError::Overflow)
    }

    /// Fallible division by a decimal factor (use `/` operator for infallible version that panics on overflow)
    #[allow(clippy::should_implement_trait)]
    pub fn div(self, divisor: Decimal) -> Result<Money, MoneyError> {
        self.checked_div(divisor).ok_or(MoneyError::Underflow)
    }

    /// Checked multiplication by a decimal factor
    pub fn checked_mul(self, factor: Decimal) -> Option<Money> {
        let result = (Decimal::from(self.0) * factor).round_dp(0);
        result.to_i64().map(Money)
    }

    /// Checked division by a decimal factor
    pub fn checked_div(self, divisor: Decimal) -> Option<Money> {
        if divisor == Decimal::ZERO {
            return None;
        }
        let result = (Decimal::from(self.0) / divisor).round_dp(0);
        result.to_i64().map(Money)
    }

    /// Split proportionally by weights (basis points sum = 10000)
    /// Returns a vector of Money amounts that sum to self
    pub fn split_proportional(&self, weights: &[Weight]) -> Result<Vec<Money>, MoneyError> {
        if weights.is_empty() {
            return Err(MoneyError::EmptyWeights);
        }

        let total_weight: u32 = weights.iter().map(|w| w.basis_points()).sum();
        if total_weight != 10_000 {
            return Err(MoneyError::InvalidWeightSum {
                total: total_weight,
            });
        }

        let mut results = Vec::with_capacity(weights.len());
        let mut remaining = *self;

        for (i, weight) in weights.iter().enumerate() {
            if i == weights.len() - 1 {
                // Last item gets the remainder to avoid rounding errors
                results.push(remaining);
            } else {
                let amount = self
                    .checked_mul(weight.as_decimal())
                    .ok_or(MoneyError::Overflow)?;
                remaining = remaining.checked_sub(amount).ok_or(MoneyError::Underflow)?;
                results.push(amount);
            }
        }

        Ok(results)
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Format as BRL: R$ 1.234,56
        let reais = self.reais();
        let formatted = format!("R$ {}", reais.to_string().replace('.', ","));
        f.write_str(&formatted)
    }
}

impl FromStr for Money {
    type Err = MoneyError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // Parse "R$ 1.234,56" or "1234.56" or "123456" (cents)
        let cleaned = s
            .replace("R$", "")
            .replace(" ", "")
            .replace(".", "")
            .replace(",", ".");

        if let Ok(cents) = cleaned.parse::<i64>() {
            // If no decimal point, assume it's already in cents
            if !s.contains(',') && !s.contains('.') {
                return Ok(Money::from_cents(cents));
            }
        }

        let reais = cleaned
            .parse::<Decimal>()
            .map_err(|_| MoneyError::InvalidFormat)?;
        Money::from_reais(reais)
    }
}

impl Add for Money {
    type Output = Money;

    fn add(self, other: Money) -> Money {
        self.checked_add(other).expect("Money addition overflow")
    }
}

impl Sub for Money {
    type Output = Money;

    fn sub(self, other: Money) -> Money {
        self.checked_sub(other)
            .expect("Money subtraction underflow")
    }
}

impl Mul<Decimal> for Money {
    type Output = Money;

    fn mul(self, factor: Decimal) -> Money {
        self.checked_mul(factor)
            .expect("Money multiplication overflow")
    }
}

impl Div<Decimal> for Money {
    type Output = Money;

    fn div(self, divisor: Decimal) -> Money {
        self.checked_div(divisor)
            .expect("Money division by zero or overflow")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn money_from_reais() {
        let money = Money::from_reais(dec!(10.50)).unwrap();
        assert_eq!(money.cents(), 1050);
    }

    #[test]
    fn money_from_cents() {
        let money = Money::from_cents(1050);
        assert_eq!(money.reais(), dec!(10.50));
    }

    #[test]
    fn money_add_sub() {
        let a = Money::from_cents(1000);
        let b = Money::from_cents(500);
        assert_eq!((a + b).cents(), 1500);
        assert_eq!((a - b).cents(), 500);
    }

    #[test]
    fn money_split_proportional() {
        let total = Money::from_cents(10000); // R$ 100,00
        let weights = vec![
            Weight::from_basis_points(5000).unwrap(), // 50%
            Weight::from_basis_points(3000).unwrap(), // 30%
            Weight::from_basis_points(2000).unwrap(), // 20%
        ];
        let splits = total.split_proportional(&weights).unwrap();
        assert_eq!(splits[0].cents(), 5000);
        assert_eq!(splits[1].cents(), 3000);
        assert_eq!(splits[2].cents(), 2000);
        assert_eq!(splits.iter().map(|m| m.cents()).sum::<i64>(), 10000);
    }

    #[test]
    fn money_split_proportional_rounding() {
        // R$ 10,00 split 33/33/34
        let total = Money::from_cents(1000);
        let weights = vec![
            Weight::from_basis_points(3333).unwrap(),
            Weight::from_basis_points(3333).unwrap(),
            Weight::from_basis_points(3334).unwrap(),
        ];
        let splits = total.split_proportional(&weights).unwrap();
        // Last gets remainder to handle rounding
        assert_eq!(splits.iter().map(|m| m.cents()).sum::<i64>(), 1000);
    }
}
