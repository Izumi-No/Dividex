use crate::modules::billing::domain::entities::{BillItem, BillItemSplit, BillSplit};
use crate::modules::billing::domain::errors::BillingError;
use crate::modules::billing::domain::events::DomainEvent;
use crate::modules::billing::domain::value_objects::{
    BillCategory, BillId, BillItemId, BillStatus, BillTypeId, BlameInfo, OcrResult, SplitMethod,
};
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId, Money, Period};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use time::OffsetDateTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bill {
    id: BillId,
    household_id: HouseholdId,
    bill_type_id: Option<BillTypeId>,
    name: String,
    category: BillCategory,
    period: Period,
    total_amount: Money,
    status: BillStatus,
    split_method: SplitMethod,
    notes: Option<String>,
    created_by: MemberId,
    pub items: Vec<BillItem>,
    pub splits: Vec<BillSplit>,
    created_at: OffsetDateTime,
    confirmed_at: Option<OffsetDateTime>,
    settled_at: Option<OffsetDateTime>,
    blame: BlameInfo,
    #[serde(skip)]
    events: Vec<DomainEvent>,
}

impl Bill {
    #[allow(clippy::too_many_arguments)]
    pub fn create_draft(
        household_id: HouseholdId,
        bill_type_id: Option<BillTypeId>,
        name: String,
        category: BillCategory,
        period: Period,
        total_amount: Money,
        notes: Option<String>,
        created_by: MemberId,
        items: Vec<BillItem>,
        splits: Vec<BillSplit>,
    ) -> Result<Self, BillingError> {
        let blame = BlameInfo::new_manual(created_by);

        let mut bill = Bill {
            id: BillId::default(),
            household_id,
            bill_type_id,
            name,
            category,
            period,
            total_amount,
            status: BillStatus::Draft,
            split_method: category.default_split_method(),
            notes,
            created_by,
            items,
            splits,
            created_at: OffsetDateTime::now_utc(),
            confirmed_at: None,
            settled_at: None,
            blame,
            events: vec![],
        };

        bill.add_event(DomainEvent::BillCreated {
            bill_id: bill.id,
            household_id: bill.household_id,
            bill_type_id: bill.bill_type_id,
            category: bill.category,
            total_amount,
            created_by,
            occurred_at: bill.created_at,
        });

        Ok(bill)
    }

    pub fn create_from_ocr(
        household_id: HouseholdId,
        ocr_result: OcrResult,
        created_by: MemberId,
        _member_map: &HashMap<String, MemberId>,
    ) -> Result<Self, BillingError> {
        let blame = BlameInfo::new_ocr(
            created_by,
            crate::modules::billing::domain::value_objects::OcrMetadata {
                confidence: ocr_result.confidence,
                provider: "manual".to_string(),
                raw_text: ocr_result.raw_text.clone(),
                document_type: Some("receipt".to_string()),
            },
        );

        let period = ocr_result
            .issue_date
            .map(|d| {
                Period::new(d, d).unwrap_or_else(|_| {
                    let today = OffsetDateTime::now_utc().date();
                    Period::new(today, today).unwrap()
                })
            })
            .unwrap_or_else(|| {
                let today = OffsetDateTime::now_utc().date();
                Period::new(today, today).unwrap()
            });

        let category = BillCategory::Other;

        let items: Result<Vec<BillItem>, BillingError> = ocr_result
            .items
            .iter()
            .map(|item_data| {
                BillItem::new(
                    BillId::nil(),
                    item_data.description.clone(),
                    item_data.quantity.unwrap_or(Decimal::ONE),
                    item_data.unit_price.unwrap_or(item_data.total_price),
                    None,
                    category.default_split_method(),
                    serde_json::json!({}),
                    blame.clone(),
                )
            })
            .collect();
        let items = items?;

        let mut bill = Bill {
            id: BillId::default(),
            household_id,
            bill_type_id: None,
            name: format!(
                "{} - {}",
                ocr_result
                    .merchant_name
                    .clone()
                    .unwrap_or_else(|| "Receipt".to_string()),
                period.start()
            ),
            category,
            period,
            total_amount: ocr_result.total_amount,
            status: BillStatus::Draft,
            split_method: category.default_split_method(),
            notes: Some(format!(
                "OCR imported: confidence {:.0}%",
                ocr_result.confidence * 100.0
            )),
            created_by,
            items,
            splits: Vec::new(),
            created_at: OffsetDateTime::now_utc(),
            confirmed_at: None,
            settled_at: None,
            blame,
            events: vec![],
        };

        bill.add_event(DomainEvent::BillCreated {
            bill_id: bill.id,
            household_id: bill.household_id,
            bill_type_id: None,
            category: bill.category,
            total_amount: ocr_result.total_amount,
            created_by,
            occurred_at: bill.created_at,
        });

        Ok(bill)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstruct(
        id: BillId,
        household_id: HouseholdId,
        bill_type_id: Option<BillTypeId>,
        name: String,
        category: BillCategory,
        period: Period,
        total_amount: Money,
        status: BillStatus,
        split_method: SplitMethod,
        notes: Option<String>,
        created_by: MemberId,
        items: Vec<BillItem>,
        splits: Vec<BillSplit>,
        created_at: OffsetDateTime,
        confirmed_at: Option<OffsetDateTime>,
        settled_at: Option<OffsetDateTime>,
        blame: BlameInfo,
    ) -> Self {
        Bill {
            id,
            household_id,
            bill_type_id,
            name,
            category,
            period,
            total_amount,
            status,
            split_method,
            notes,
            created_by,
            items,
            splits,
            created_at,
            confirmed_at,
            settled_at,
            blame,
            events: vec![],
        }
    }

    pub fn confirm(&mut self, confirmed_by: MemberId) -> Result<(), BillingError> {
        match self.status {
            BillStatus::Draft => {
                self.validate_all()?;
                self.status = BillStatus::Confirmed;
                self.confirmed_at = Some(OffsetDateTime::now_utc());
                self.add_event(DomainEvent::BillConfirmed {
                    bill_id: self.id,
                    household_id: self.household_id,
                    confirmed_by,
                    occurred_at: self.confirmed_at.unwrap(),
                });
                Ok(())
            }
            BillStatus::Confirmed => Err(BillingError::BillAlreadyConfirmed),
            BillStatus::Settled => Err(BillingError::BillAlreadySettled),
        }
    }

    pub fn settle(&mut self, settled_by: MemberId) -> Result<(), BillingError> {
        match self.status {
            BillStatus::Confirmed => {
                self.status = BillStatus::Settled;
                self.settled_at = Some(OffsetDateTime::now_utc());
                self.add_event(DomainEvent::BillSettled {
                    bill_id: self.id,
                    household_id: self.household_id,
                    settled_by,
                    occurred_at: self.settled_at.unwrap(),
                });
                Ok(())
            }
            BillStatus::Draft => Err(BillingError::BillNotConfirmed),
            BillStatus::Settled => Err(BillingError::BillAlreadySettled),
        }
    }

    pub fn add_item(&mut self, mut item: BillItem, blame: BlameInfo) -> Result<(), BillingError> {
        if self.status != BillStatus::Draft {
            return Err(BillingError::BillNotEditable(self.status));
        }
        item.set_blame(blame);
        let event = DomainEvent::BillItemAdded {
            bill_id: self.id,
            item_id: item.id(),
            description: item.description().to_string(),
            amount: item.total_price(),
            added_by: self.created_by,
            occurred_at: OffsetDateTime::now_utc(),
        };
        self.items.push(item);
        self.add_event(event);
        Ok(())
    }

    pub fn recalculate_splits(
        &mut self,
        new_splits: Vec<BillSplit>,
        blame: BlameInfo,
    ) -> Result<(), BillingError> {
        if self.status == BillStatus::Settled {
            return Err(BillingError::BillAlreadySettled);
        }

        let total: Money = new_splits
            .iter()
            .try_fold(Money::ZERO, |acc, s| acc.add(s.amount_calculated()))?;

        if total != self.total_amount {
            return Err(BillingError::SplitAmountMismatch);
        }

        self.splits = new_splits;
        self.blame = blame;
        self.add_event(DomainEvent::BillSplitRecalculated {
            bill_id: self.id,
            household_id: self.household_id,
            recalculated_by: self.created_by,
            occurred_at: OffsetDateTime::now_utc(),
        });
        Ok(())
    }

    pub fn update_item_splits(
        &mut self,
        item_id: BillItemId,
        new_splits: Vec<BillItemSplit>,
        _blame: BlameInfo,
    ) -> Result<(), BillingError> {
        if self.status != BillStatus::Draft {
            return Err(BillingError::BillNotEditable(self.status));
        }
        let item = self
            .items
            .iter_mut()
            .find(|i| i.id() == item_id)
            .ok_or(BillingError::ItemNotFound)?;
        item.set_splits(new_splits);
        Ok(())
    }

    pub fn validate_all(&self) -> Result<(), BillingError> {
        let split_total: Money = self
            .splits
            .iter()
            .try_fold(Money::ZERO, |acc, s| acc.add(s.amount_calculated()))?;

        if split_total != self.total_amount {
            return Err(BillingError::SplitAmountMismatch);
        }

        let weight_sum: u32 = self.splits.iter().map(|s| s.weight().basis_points()).sum();

        if weight_sum != 10000 {
            return Err(BillingError::InvalidWeightSum);
        }

        if !self.items.is_empty() {
            let items_total: Money = self
                .items
                .iter()
                .try_fold(Money::ZERO, |acc, i| acc.add(i.total_price()))?;

            if items_total != self.total_amount {
                return Err(BillingError::ItemsTotalMismatch);
            }

            for item in &self.items {
                item.validate_splits()?;
            }
        }

        Ok(())
    }

    pub fn take_events(&mut self) -> Vec<DomainEvent> {
        std::mem::take(&mut self.events)
    }

    fn add_event(&mut self, event: DomainEvent) {
        self.events.push(event);
    }

    pub fn id(&self) -> BillId {
        self.id
    }
    pub fn household_id(&self) -> HouseholdId {
        self.household_id
    }
    pub fn bill_type_id(&self) -> Option<BillTypeId> {
        self.bill_type_id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn category(&self) -> BillCategory {
        self.category
    }
    pub fn period(&self) -> Period {
        self.period
    }
    pub fn total_amount(&self) -> Money {
        self.total_amount
    }
    pub fn status(&self) -> BillStatus {
        self.status
    }
    pub fn split_method(&self) -> SplitMethod {
        self.split_method
    }
    pub fn notes(&self) -> Option<&str> {
        self.notes.as_deref()
    }
    pub fn created_by(&self) -> MemberId {
        self.created_by
    }
    pub fn items(&self) -> &[BillItem] {
        &self.items
    }
    pub fn splits(&self) -> &[BillSplit] {
        &self.splits
    }
    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }
    pub fn confirmed_at(&self) -> Option<OffsetDateTime> {
        self.confirmed_at
    }
    pub fn settled_at(&self) -> Option<OffsetDateTime> {
        self.settled_at
    }
    pub fn blame(&self) -> &BlameInfo {
        &self.blame
    }
}
