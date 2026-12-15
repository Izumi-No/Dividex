use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct CreateHouseholdInput {
    #[garde(length(min = 1, max = 100))]
    pub name: String,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct AddMemberInput {
    /// Identity user to attach to this household.
    pub user_id: Uuid,

    #[garde(length(min = 1, max = 100))]
    pub name: String,

    #[garde(range(min = 0, max = 10000))]
    pub weight_bps: u32,

    pub is_admin: bool,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct RemoveMemberInput {
    pub member_id: Uuid,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct UpdateMemberWeightInput {
    #[garde(range(min = 0, max = 10000))]
    pub weight_bps: u32,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct UpdateHouseholdNameInput {
    #[garde(length(min = 1, max = 100))]
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Validate)]
#[cfg_attr(feature = "api-docs", derive(utoipa::IntoParams))]
pub struct ListHouseholdsQuery {
    pub limit: Option<u32>,
    pub cursor: Option<Uuid>,
}
