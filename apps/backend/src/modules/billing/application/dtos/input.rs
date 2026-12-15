use crate::modules::billing::domain::value_objects::BillTypeId;
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId};
use garde::Validate;
use serde::Deserialize;
use time::Date;
use uuid::Uuid;

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct CreateBillFromOCRRequest {
    pub household_id: Uuid,
    pub file: Vec<u8>, // In practice, this would be multipart form data
    pub member_hints: Option<std::collections::HashMap<String, MemberId>>,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct UpdateBillInput {
    pub name: Option<String>,
    pub notes: Option<String>,
    pub status: Option<String>,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::IntoParams, utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct ListBillsQuery {
    pub household_id: HouseholdId,
    pub bill_type_id: Option<BillTypeId>,
    pub category: Option<String>,
    pub status: Option<String>,
    pub period_start: Option<Date>,
    pub period_end: Option<Date>,
    pub created_by: Option<MemberId>,
    pub limit: Option<u32>,
    pub cursor: Option<Uuid>,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::IntoParams, utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct GetMonthlyBalancesQuery {
    pub household_id: HouseholdId,
    pub month: Date, // First day of month
}

#[cfg_attr(feature = "api-docs", derive(utoipa::IntoParams, utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct GetSpendingByCategoryQuery {
    pub household_id: HouseholdId,
    pub period_start: Date,
    pub period_end: Date,
}
