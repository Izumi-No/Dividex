use crate::modules::household::domain::aggregates::Household;
use crate::modules::household::domain::entities::Member;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HouseholdView {
    pub id: Uuid,
    pub name: String,
    pub created_by: Uuid,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub member_count: usize,
}

impl From<&Household> for HouseholdView {
    fn from(household: &Household) -> Self {
        Self {
            id: household.id().into(),
            name: household.name().to_string(),
            created_by: household.created_by().into(),
            created_at: household.created_at(),
            updated_at: household.updated_at(),
            member_count: household.active_members().len(),
        }
    }
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HouseholdDetailView {
    pub id: Uuid,
    pub name: String,
    pub created_by: Uuid,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub members: Vec<MemberView>,
}

impl From<&Household> for HouseholdDetailView {
    fn from(household: &Household) -> Self {
        Self {
            id: household.id().into(),
            name: household.name().to_string(),
            created_by: household.created_by().into(),
            created_at: household.created_at(),
            updated_at: household.updated_at(),
            members: household
                .active_members()
                .iter()
                .map(|m| MemberView::from(*m))
                .collect(),
        }
    }
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemberView {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub weight_bps: u32,
    pub weight_percentage: f64,
    pub is_admin: bool,
    pub joined_at: OffsetDateTime,
    pub left_at: Option<OffsetDateTime>,
}

impl From<&Member> for MemberView {
    fn from(member: &Member) -> Self {
        Self {
            id: member.id().into(),
            user_id: member.user_id().into(),
            name: member.name().to_string(),
            weight_bps: member.weight_default().basis_points(),
            weight_percentage: member.weight_default().as_percentage(),
            is_admin: member.is_admin(),
            joined_at: member.joined_at(),
            left_at: member.left_at(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemberSplitView {
    pub member_id: Uuid,
    pub user_id: Uuid,
    pub member_name: String,
    pub weight_bps: u32,
    pub amount_cents: i64,
}
