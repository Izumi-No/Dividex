use crate::modules::billing::domain::entities::{BillItem, BillItemSplit, BillSplit};
use crate::modules::billing::domain::errors::BillingError;
use crate::modules::billing::domain::value_objects::{BillId, BlameInfo, SplitMethod};
use crate::modules::household::domain::aggregates::Household;
use crate::modules::household::domain::value_objects::{MemberId, Money, Weight};
use std::collections::HashMap;

pub struct SplitCalculator;

impl SplitCalculator {
    /// Calculate bill-level splits from member default weights
    pub fn calculate_bill_splits(
        total: Money,
        household: &Household,
        split_method: SplitMethod,
        blame: BlameInfo,
    ) -> Result<Vec<BillSplit>, BillingError> {
        let members = household.active_members();
        if members.is_empty() {
            return Err(BillingError::BillNotFound); // Reusing for empty household
        }

        match split_method {
            SplitMethod::Equal => {
                let weight = Weight::from_basis_points(10000 / members.len() as u32)?;
                let splits: Result<Vec<_>, _> = members
                    .iter()
                    .map(|m| {
                        BillSplit::new(
                            BillId::nil(), // bill_id set by aggregate
                            m.id(),
                            weight,
                            total,
                            false,
                            blame.clone(),
                        )
                    })
                    .collect();
                splits
            }
            SplitMethod::Proportional => {
                let weights: Vec<Weight> = members.iter().map(|m| m.weight_default()).collect();
                let amounts = total.split_proportional(&weights)?;

                let splits = members
                    .iter()
                    .zip(amounts)
                    .zip(weights)
                    .map(|((member, amount), weight)| {
                        let mut split = BillSplit::new(
                            BillId::nil(),
                            member.id(),
                            weight,
                            total,
                            false,
                            blame.clone(),
                        )
                        .unwrap();
                        split.set_amount_calculated(amount);
                        split
                    })
                    .collect();
                Ok(splits)
            }
            SplitMethod::PerItem => {
                // Bill-level splits not used for PerItem
                Ok(vec![])
            }
            SplitMethod::Custom => {
                // Custom splits provided externally
                Ok(vec![])
            }
        }
    }

    /// Calculate per-item splits (for Market/Provisions)
    pub fn calculate_item_splits(
        item: &BillItem,
        household: &Household,
        _blame: BlameInfo,
    ) -> Result<Vec<BillItemSplit>, BillingError> {
        let members = household.active_members();
        if members.is_empty() {
            return Err(BillingError::BillNotFound);
        }

        // Default: proportional to member weights
        let weights: Vec<Weight> = members.iter().map(|m| m.weight_default()).collect();
        let amounts = item.total_price().split_proportional(&weights)?;

        let splits = members
            .iter()
            .zip(amounts)
            .zip(weights)
            .map(|((member, amount), weight)| {
                let mut split =
                    BillItemSplit::new(item.id(), member.id(), weight, item.total_price(), false)
                        .unwrap();
                split.set_amount_calculated(amount);
                split
            })
            .collect();

        Ok(splits)
    }

    /// Recalculate with usage factors (IoT-adjusted)
    pub fn adjust_by_usage(
        _total: Money,
        base_splits: &[BillSplit],
        usage_factors: &HashMap<MemberId, f64>,
        blame: BlameInfo,
    ) -> Result<Vec<BillSplit>, BillingError> {
        // Calculate weighted total with usage factors
        let mut weighted_amounts = Vec::new();
        let mut total_weighted = 0.0;

        for split in base_splits {
            let factor = usage_factors
                .get(&split.member_id())
                .copied()
                .unwrap_or(1.0);
            let weighted = split.amount_calculated().cents() as f64 * factor;
            weighted_amounts.push(weighted);
            total_weighted += weighted;
        }

        // Redistribute proportionally
        let mut adjusted = Vec::with_capacity(base_splits.len());
        for (i, split) in base_splits.iter().enumerate() {
            let proportion = if total_weighted > 0.0 {
                weighted_amounts[i] / total_weighted
            } else {
                1.0 / base_splits.len() as f64
            };
            let adjusted_cents =
                (split.amount_calculated().cents() as f64 * proportion).round() as i64;
            let new_split = BillSplit::reconstruct(
                split.id(),
                split.bill_id(),
                split.member_id(),
                split.weight(),
                Money::from_cents(adjusted_cents),
                split.is_custom(),
                blame.clone(),
            );
            adjusted.push(new_split);
        }

        Ok(adjusted)
    }
}
