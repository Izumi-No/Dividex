use crate::modules::identity::domain::User;
use serde::Serialize;
use time::format_description::well_known::Rfc3339;

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Serialize)]
pub struct UserView {
    pub id: String,
    pub email: String,
    pub role: String,
    pub created_at: String,
    pub updated_at: String,
}

impl From<&User> for UserView {
    fn from(user: &User) -> Self {
        let role_str: &'static str = user.role().into();
        Self {
            id: user.id().to_string(),
            email: user.email().to_string(),
            role: role_str.to_string(),
            created_at: user.created_at().format(&Rfc3339).unwrap_or_default(),
            updated_at: user.updated_at().format(&Rfc3339).unwrap_or_default(),
        }
    }
}

#[cfg_attr(feature = "api-docs", derive(utoipa::ToSchema))]
#[derive(Debug, Clone, Serialize)]
pub struct AuthTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub access_expires_at: String,
    pub refresh_expires_at: String,
    pub session_id: String,
}
