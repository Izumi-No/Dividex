use garde::Validate;

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Validate, serde::Deserialize)]
pub struct RegisterInput {
    #[garde(email)]
    pub email: String,

    #[garde(length(min = 8, max = 128))]
    pub password: String,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Validate, serde::Deserialize)]
pub struct LoginInput {
    #[garde(email)]
    pub email: String,

    #[garde(length(min = 1))]
    pub password: String,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Validate, serde::Deserialize)]
pub struct RefreshInput {
    #[garde(length(min = 36))]
    pub session_id: String,

    #[garde(length(min = 1))]
    pub refresh_token: String,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Validate, serde::Deserialize)]
pub struct RevokeInput {
    #[garde(length(min = 36))]
    pub session_id: String,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Validate, serde::Deserialize)]
pub struct ChangePasswordInput {
    #[garde(length(min = 1))]
    pub current_password: String,

    #[garde(length(min = 8, max = 128))]
    pub new_password: String,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Validate, serde::Deserialize)]
pub struct DemoteInput {
    #[garde(length(min = 36))]
    pub user_id: String,
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Validate, serde::Deserialize)]
pub struct RemoveInput {
    #[garde(length(min = 36))]
    pub user_id: String,
}
