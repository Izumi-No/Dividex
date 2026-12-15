use crate::modules::household::domain::value_objects::{HouseholdId, MemberId, Weight};
use crate::modules::identity::domain::value_objects::UserId;
use serde::Serialize;
use time::OffsetDateTime;

#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub enum DomainEvent {
    HouseholdCreated {
        household_id: HouseholdId,
        name: String,
        created_by: UserId,
        occurred_at: OffsetDateTime,
    },
    MemberAdded {
        household_id: HouseholdId,
        member_id: MemberId,
        user_id: UserId,
        added_by: UserId,
        occurred_at: OffsetDateTime,
    },
    MemberRemoved {
        household_id: HouseholdId,
        member_id: MemberId,
        user_id: UserId,
        removed_by: UserId,
        occurred_at: OffsetDateTime,
    },
    MemberWeightUpdated {
        household_id: HouseholdId,
        member_id: MemberId,
        user_id: UserId,
        old_weight: Weight,
        new_weight: Weight,
        updated_by: UserId,
        occurred_at: OffsetDateTime,
    },
}

impl DomainEvent {
    pub fn event_type(&self) -> &'static str {
        match self {
            DomainEvent::HouseholdCreated { .. } => "household.created",
            DomainEvent::MemberAdded { .. } => "member.added",
            DomainEvent::MemberRemoved { .. } => "member.removed",
            DomainEvent::MemberWeightUpdated { .. } => "member.weight_updated",
        }
    }

    pub fn aggregate_type(&self) -> &'static str {
        match self {
            DomainEvent::HouseholdCreated { .. } => "household",
            DomainEvent::MemberAdded { .. }
            | DomainEvent::MemberRemoved { .. }
            | DomainEvent::MemberWeightUpdated { .. } => "member",
        }
    }

    pub fn aggregate_id(&self) -> HouseholdId {
        match self {
            DomainEvent::HouseholdCreated { household_id, .. }
            | DomainEvent::MemberAdded { household_id, .. }
            | DomainEvent::MemberRemoved { household_id, .. }
            | DomainEvent::MemberWeightUpdated { household_id, .. } => *household_id,
        }
    }
}

// Concrete event structs for serialization
#[derive(Debug, Clone, Serialize)]
pub struct HouseholdCreated {
    pub household_id: HouseholdId,
    pub name: String,
    pub created_by: UserId,
    pub occurred_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemberAdded {
    pub household_id: HouseholdId,
    pub member_id: MemberId,
    pub user_id: UserId,
    pub added_by: UserId,
    pub occurred_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemberRemoved {
    pub household_id: HouseholdId,
    pub member_id: MemberId,
    pub user_id: UserId,
    pub removed_by: UserId,
    pub occurred_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemberWeightUpdated {
    pub household_id: HouseholdId,
    pub member_id: MemberId,
    pub user_id: UserId,
    pub old_weight: Weight,
    pub new_weight: Weight,
    pub updated_by: UserId,
    pub occurred_at: OffsetDateTime,
}
