use crate::modules::billing::domain::value_objects::{
    BillCategory, BillId, BillItemId, BillTypeId,
};
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId, Money};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub enum DomainEvent {
    BillCreated {
        bill_id: BillId,
        household_id: HouseholdId,
        bill_type_id: Option<BillTypeId>,
        category: BillCategory,
        total_amount: Money,
        created_by: MemberId,
        occurred_at: OffsetDateTime,
    },
    BillConfirmed {
        bill_id: BillId,
        household_id: HouseholdId,
        confirmed_by: MemberId,
        occurred_at: OffsetDateTime,
    },
    BillSettled {
        bill_id: BillId,
        household_id: HouseholdId,
        settled_by: MemberId,
        occurred_at: OffsetDateTime,
    },
    BillSplitRecalculated {
        bill_id: BillId,
        household_id: HouseholdId,
        recalculated_by: MemberId,
        occurred_at: OffsetDateTime,
    },
    BillItemAdded {
        bill_id: BillId,
        item_id: BillItemId,
        description: String,
        amount: Money,
        added_by: MemberId,
        occurred_at: OffsetDateTime,
    },
    BillTypeCreated {
        bill_type_id: BillTypeId,
        household_id: HouseholdId,
        category: BillCategory,
        created_by: MemberId,
        occurred_at: OffsetDateTime,
    },
}

impl DomainEvent {
    pub fn event_type(&self) -> &'static str {
        match self {
            DomainEvent::BillCreated { .. } => "bill.created",
            DomainEvent::BillConfirmed { .. } => "bill.confirmed",
            DomainEvent::BillSettled { .. } => "bill.settled",
            DomainEvent::BillSplitRecalculated { .. } => "bill.split_recalculated",
            DomainEvent::BillItemAdded { .. } => "bill.item_added",
            DomainEvent::BillTypeCreated { .. } => "bill_type.created",
        }
    }

    pub fn aggregate_type(&self) -> &'static str {
        match self {
            DomainEvent::BillTypeCreated { .. } => "bill_type",
            _ => "bill",
        }
    }

    pub fn aggregate_id(&self) -> uuid::Uuid {
        match self {
            DomainEvent::BillCreated { bill_id, .. }
            | DomainEvent::BillConfirmed { bill_id, .. }
            | DomainEvent::BillSettled { bill_id, .. }
            | DomainEvent::BillSplitRecalculated { bill_id, .. }
            | DomainEvent::BillItemAdded { bill_id, .. } => (*bill_id).into(),
            DomainEvent::BillTypeCreated { bill_type_id, .. } => (*bill_type_id).into(),
        }
    }
}
