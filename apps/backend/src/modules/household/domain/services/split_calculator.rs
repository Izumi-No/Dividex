use crate::modules::household::domain::aggregates::Household;
use crate::modules::household::domain::errors::HouseholdError;
use crate::modules::household::domain::value_objects::{Money, Weight};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Domain service for calculating splits based on member weights
pub struct SplitCalculator;

impl SplitCalculator {
    /// Calculates proportional splits for all active members in a household
    pub fn calculate_household_splits(
        total: Money,
        household: &Household,
    ) -> Result<Vec<MemberSplit>, HouseholdError> {
        let members = household.active_members();
        if members.is_empty() {
            return Err(HouseholdError::MemberNotFound);
        }

        let weights: Vec<Weight> = members.iter().map(|m| m.weight_default()).collect();
        let total_weight: u32 = weights.iter().map(|w| w.basis_points()).sum();

        if total_weight != 10_000 {
            return Err(HouseholdError::Money(
                crate::modules::household::domain::errors::MoneyError::InvalidWeightSum {
                    total: total_weight,
                },
            ));
        }

        let amounts = total.split_proportional(&weights)?;

        let splits = members
            .into_iter()
            .zip(amounts)
            .zip(weights)
            .map(|((member, amount), weight)| MemberSplit {
                member_id: member.id(),
                user_id: member.user_id(),
                weight,
                amount,
            })
            .collect();

        Ok(splits)
    }

    /// Calculates equal splits for all active members
    pub fn calculate_equal_splits(
        total: Money,
        household: &Household,
    ) -> Result<Vec<MemberSplit>, HouseholdError> {
        let members = household.active_members();
        if members.is_empty() {
            return Err(HouseholdError::MemberNotFound);
        }

        let count = members.len() as u32;
        let weight_per_member = Weight::from_basis_points(10_000 / count)?;

        // Handle remainder
        let base_amount = total / rust_decimal::Decimal::from(count);
        let remainder_cents = total.cents() % count as i64;

        let mut splits = Vec::with_capacity(members.len());
        for (i, member) in members.into_iter().enumerate() {
            let mut amount = base_amount;
            if i < remainder_cents as usize {
                amount = amount + Money::from_cents(1);
            }
            splits.push(MemberSplit {
                member_id: member.id(),
                user_id: member.user_id(),
                weight: weight_per_member,
                amount,
            });
        }

        Ok(splits)
    }

    /// Adjusts splits by usage factors (IoT-adjusted)
    /// usage_factors: member_id -> factor (1.0 = normal, >1.0 = higher usage)
    pub fn adjust_by_usage(
        base_splits: &[MemberSplit],
        usage_factors: &HashMap<uuid::Uuid, f64>,
        _blame_user_id: uuid::Uuid,
    ) -> Result<Vec<MemberSplit>, HouseholdError> {
        // Calculate weighted total with usage factors
        let mut weighted_amounts = Vec::new();
        let mut total_weighted = 0.0;

        for split in base_splits {
            let factor = usage_factors
                .get(&split.user_id.into())
                .copied()
                .unwrap_or(1.0);
            let weighted = split.amount.cents() as f64 * factor;
            weighted_amounts.push(weighted);
            total_weighted += weighted;
        }

        // Redistribute proportionally
        let mut adjusted = Vec::with_capacity(base_splits.len());
        for (i, split) in base_splits.iter().enumerate() {
            let _factor = usage_factors
                .get(&split.user_id.into())
                .copied()
                .unwrap_or(1.0);
            let proportion = if total_weighted > 0.0 {
                weighted_amounts[i] / total_weighted
            } else {
                1.0 / base_splits.len() as f64
            };
            let adjusted_cents = (split.amount.cents() as f64 * proportion).round() as i64;
            adjusted.push(MemberSplit {
                member_id: split.member_id,
                user_id: split.user_id,
                weight: split.weight,
                amount: Money::from_cents(adjusted_cents),
            });
        }

        Ok(adjusted)
    }
}

/// Result of a split calculation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemberSplit {
    pub member_id: crate::modules::household::domain::value_objects::MemberId,
    pub user_id: crate::modules::identity::domain::value_objects::UserId,
    pub weight: Weight,
    pub amount: Money,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::household::domain::aggregates::Household;
    use crate::modules::household::domain::value_objects::{Money, Weight};
    use crate::modules::identity::domain::value_objects::UserId;

    #[test]
    fn split_calculator_proportional() {
        let mut household = Household::create("Test".to_string(), UserId::default()).unwrap();
        let owner_id = household.admin_members()[0].id();

        // Add second member with 30% weight, then rebalance the owner to 70%
        // so the household weights still sum to 100% (10_000 bps).
        let _ = household
            .add_member(
                UserId::default(),
                "Member2".to_string(),
                Weight::from_basis_points(3000).unwrap(),
                false,
                UserId::default(),
            )
            .unwrap();
        household
            .update_member_weight(
                owner_id,
                Weight::from_basis_points(7000).unwrap(),
                UserId::default(),
            )
            .unwrap();
        let _ = household.take_events();

        let total = Money::from_cents(10000); // R$ 100,00
        let splits = SplitCalculator::calculate_household_splits(total, &household).unwrap();

        assert_eq!(splits.len(), 2);
        // First member (owner) has 70% (10000 - 3000 = 7000)
        // Second member has 30%
        assert_eq!(splits[0].amount.cents(), 7000);
        assert_eq!(splits[1].amount.cents(), 3000);
    }

    #[test]
    fn split_calculator_equal() {
        let mut household = Household::create("Test".to_string(), UserId::default()).unwrap();
        let _ = household
            .add_member(
                UserId::default(),
                "Member2".to_string(),
                Weight::from_basis_points(5000).unwrap(),
                false,
                UserId::default(),
            )
            .unwrap();

        let total = Money::from_cents(10000);
        let splits = SplitCalculator::calculate_equal_splits(total, &household).unwrap();

        assert_eq!(splits.len(), 2);
        assert_eq!(splits[0].amount.cents(), 5000);
        assert_eq!(splits[1].amount.cents(), 5000);
    }
}
