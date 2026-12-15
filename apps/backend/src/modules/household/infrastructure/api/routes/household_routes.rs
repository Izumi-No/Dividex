use crate::modules::household::application::commands::{
    AddMemberCommand, RemoveMemberCommand, UpdateMemberWeightCommand,
};
use crate::modules::household::application::dtos::input::{
    AddMemberInput, CreateHouseholdInput, ListHouseholdsQuery, UpdateHouseholdNameInput,
    UpdateMemberWeightInput,
};
use crate::modules::household::application::errors::ApplicationError;
use crate::modules::household::application::handlers::HouseholdHandler;
use crate::modules::household::application::ports::{
    EventPublisher, HouseholdRepository, TransactionalEventPublisher,
};
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId};
use crate::modules::identity::application::handlers::AccessTokenClaims;
use crate::modules::identity::domain::value_objects::UserId;
use axum::{
    Router,
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Json},
    routing::{delete, get, post},
};
use garde::Validate;
use std::sync::Arc;
use uuid::Uuid;

pub fn household_routes<R, M, P, T>() -> Router<Arc<HouseholdHandler<R, M, P, T>>>
where
    R: HouseholdRepository + Send + Sync + 'static,
    M: crate::modules::household::application::ports::MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
{
    Router::new()
        .route("/", post(create_household).get(list_households))
        .route("/me", get(get_my_household))
        .route("/{id}", get(get_household).put(update_household_name))
        .route("/{id}/members", post(add_member))
        .route(
            "/{id}/members/{member_id}",
            delete(remove_member).put(update_member_weight),
        )
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/api/v1/households",
    request_body = CreateHouseholdInput,
    responses(
        (status = 201, description = "Household created", body = HouseholdView),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Unauthorized")
    ),
    tag = "Households"
))]
pub async fn create_household<R, M, P, T>(
    State(handler): State<Arc<HouseholdHandler<R, M, P, T>>>,
    Extension(claims): Extension<AccessTokenClaims>, // From auth middleware
    Json(input): Json<CreateHouseholdInput>,
) -> Result<impl IntoResponse, AppError>
where
    R: HouseholdRepository + Send + Sync,
    M: crate::modules::household::application::ports::MemberRepository + Send + Sync,
    P: EventPublisher + Send + Sync,
    T: TransactionalEventPublisher + Send + Sync,
{
    input.validate(&())?;
    let user_id = claims.user_id;
    let cmd =
        crate::modules::household::application::commands::CreateHouseholdCommand::try_from_input(
            input.name, user_id,
        )?;
    let household = handler.create_household(cmd).await?;
    Ok((StatusCode::CREATED, Json(household)))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    get,
    path = "/api/v1/households/me",
    responses(
        (status = 200, description = "Current user's household", body = HouseholdDetailView),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Not found")
    ),
    tag = "Households"
))]
pub async fn get_my_household<R, M, P, T>(
    State(handler): State<Arc<HouseholdHandler<R, M, P, T>>>,
    Extension(claims): Extension<AccessTokenClaims>, // From auth middleware
) -> Result<impl IntoResponse, AppError>
where
    R: HouseholdRepository + Send + Sync,
    M: crate::modules::household::application::ports::MemberRepository + Send + Sync,
    P: EventPublisher + Send + Sync,
    T: TransactionalEventPublisher + Send + Sync,
{
    let household = handler.get_household_by_user(claims.user_id).await?;
    Ok(Json(household))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    get,
    path = "/api/v1/households/{id}",
    responses(
        (status = 200, description = "Household details", body = HouseholdDetailView),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Not found")
    ),
    tag = "Households"
))]
pub async fn get_household<R, M, P, T>(
    State(handler): State<Arc<HouseholdHandler<R, M, P, T>>>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError>
where
    R: HouseholdRepository + Send + Sync,
    M: crate::modules::household::application::ports::MemberRepository + Send + Sync,
    P: EventPublisher + Send + Sync,
    T: TransactionalEventPublisher + Send + Sync,
{
    let household_id = HouseholdId::from(id);
    let household = handler.get_household(household_id).await?;
    Ok(Json(household))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    get,
    path = "/api/v1/households",
    params(ListHouseholdsQuery),
    responses(
        (status = 200, description = "List of households", body = Vec<HouseholdView>),
        (status = 401, description = "Unauthorized")
    ),
    tag = "Households"
))]
pub async fn list_households<R, M, P, T>(
    State(handler): State<Arc<HouseholdHandler<R, M, P, T>>>,
    Query(query): Query<ListHouseholdsQuery>,
) -> Result<impl IntoResponse, AppError>
where
    R: HouseholdRepository + Send + Sync,
    M: crate::modules::household::application::ports::MemberRepository + Send + Sync,
    P: EventPublisher + Send + Sync,
    T: TransactionalEventPublisher + Send + Sync,
{
    query.validate(&())?;
    let limit = query.limit.unwrap_or(20);
    let cursor = query.cursor;
    let households = handler.list_households(limit, cursor).await?;
    Ok(Json(households))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    put,
    path = "/api/v1/households/{id}",
    request_body = UpdateHouseholdNameInput,
    responses(
        (status = 200, description = "Household updated"),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Not found")
    ),
    tag = "Households"
))]
pub async fn update_household_name<R, M, P, T>(
    State(handler): State<Arc<HouseholdHandler<R, M, P, T>>>,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateHouseholdNameInput>,
) -> Result<impl IntoResponse, AppError>
where
    R: HouseholdRepository + Send + Sync,
    M: crate::modules::household::application::ports::MemberRepository + Send + Sync,
    P: EventPublisher + Send + Sync,
    T: TransactionalEventPublisher + Send + Sync,
{
    input.validate(&())?;
    let household_id = HouseholdId::from(id);
    let cmd = crate::modules::household::application::commands::UpdateHouseholdNameCommand::try_from_input(
        household_id,
        input.name,
    )?;
    handler.update_household_name(cmd).await?;
    Ok(StatusCode::OK)
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/api/v1/households/{id}/members",
    request_body = AddMemberInput,
    responses(
        (status = 201, description = "Member added", body = MemberView),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Not found"),
        (status = 409, description = "Member already exists")
    ),
    tag = "Households"
))]
pub async fn add_member<R, M, P, T>(
    State(handler): State<Arc<HouseholdHandler<R, M, P, T>>>,
    Path(id): Path<Uuid>,
    Extension(claims): Extension<AccessTokenClaims>, // From auth middleware
    Json(input): Json<AddMemberInput>,
) -> Result<impl IntoResponse, AppError>
where
    R: HouseholdRepository + Send + Sync,
    M: crate::modules::household::application::ports::MemberRepository + Send + Sync,
    P: EventPublisher + Send + Sync,
    T: TransactionalEventPublisher + Send + Sync,
{
    input.validate(&())?;
    let household_id = HouseholdId::from(id);
    let user_id = claims.user_id;
    let new_user_id = UserId::from(input.user_id);

    let cmd = AddMemberCommand::try_from_input(
        household_id,
        new_user_id,
        input.name,
        input.weight_bps,
        input.is_admin,
        user_id,
    )?;

    let member = handler.add_member(cmd).await?;
    Ok((StatusCode::CREATED, Json(member)))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    delete,
    path = "/api/v1/households/{id}/members/{member_id}",
    responses(
        (status = 200, description = "Member removed"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Not found"),
        (status = 409, description = "Cannot remove last admin")
    ),
    tag = "Households"
))]
pub async fn remove_member<R, M, P, T>(
    State(handler): State<Arc<HouseholdHandler<R, M, P, T>>>,
    Path((id, member_id)): Path<(Uuid, Uuid)>,
    Extension(claims): Extension<AccessTokenClaims>, // From auth middleware
) -> Result<impl IntoResponse, AppError>
where
    R: HouseholdRepository + Send + Sync,
    M: crate::modules::household::application::ports::MemberRepository + Send + Sync,
    P: EventPublisher + Send + Sync,
    T: TransactionalEventPublisher + Send + Sync,
{
    let household_id = HouseholdId::from(id);
    let member_id = MemberId::from(member_id);

    let cmd = RemoveMemberCommand::try_from_input(household_id, member_id, claims.user_id)?;
    handler.remove_member(cmd).await?;

    Ok(StatusCode::OK)
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    put,
    path = "/api/v1/households/{id}/members/{member_id}",
    request_body = UpdateMemberWeightInput,
    responses(
        (status = 200, description = "Member weight updated"),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Not found")
    ),
    tag = "Households"
))]
pub async fn update_member_weight<R, M, P, T>(
    State(handler): State<Arc<HouseholdHandler<R, M, P, T>>>,
    Path((id, member_id)): Path<(Uuid, Uuid)>,
    Extension(claims): Extension<AccessTokenClaims>, // From auth middleware
    Json(input): Json<UpdateMemberWeightInput>,
) -> Result<impl IntoResponse, AppError>
where
    R: HouseholdRepository + Send + Sync,
    M: crate::modules::household::application::ports::MemberRepository + Send + Sync,
    P: EventPublisher + Send + Sync,
    T: TransactionalEventPublisher + Send + Sync,
{
    input.validate(&())?;
    let household_id = HouseholdId::from(id);
    let member_id = MemberId::from(member_id);

    let cmd = UpdateMemberWeightCommand::try_from_input(
        household_id,
        member_id,
        input.weight_bps,
        claims.user_id,
    )?;
    handler.update_member_weight(cmd).await?;

    Ok(StatusCode::OK)
}

// Error handling
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("unauthorized")]
    Unauthorized,
    #[error("forbidden")]
    Forbidden,
    #[error("not found: {0}")]
    NotFound(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("validation error: {0}")]
    Validation(String),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("internal error: {0}")]
    Internal(String),
    #[error(transparent)]
    Application(#[from] ApplicationError),
}

impl From<garde::Errors> for AppError {
    fn from(errors: garde::Errors) -> Self {
        AppError::Validation(errors.to_string())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        let (status, message) = match self {
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()),
            AppError::Forbidden => (StatusCode::FORBIDDEN, "Forbidden".to_string()),
            AppError::NotFound(msg) => (StatusCode::NOT_FOUND, msg),
            AppError::Conflict(msg) => (StatusCode::CONFLICT, msg),
            AppError::Validation(msg) => (StatusCode::BAD_REQUEST, msg),
            AppError::Database(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
            AppError::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
            AppError::Application(app_err) => {
                let status = match app_err {
                    ApplicationError::NotFound => StatusCode::NOT_FOUND,
                    ApplicationError::MemberNotFound => StatusCode::NOT_FOUND,
                    ApplicationError::MemberAlreadyExists => StatusCode::CONFLICT,
                    ApplicationError::LastAdmin => StatusCode::CONFLICT,
                    ApplicationError::Validation(_) => StatusCode::BAD_REQUEST,
                    _ => StatusCode::INTERNAL_SERVER_ERROR,
                };
                (status, app_err.to_string())
            }
        };

        let body = serde_json::json!({ "error": message });
        (status, Json(body)).into_response()
    }
}

// Helper trait for UserId extraction (would be implemented by auth middleware)
pub trait UserIdExtractor {
    fn user_id(&self) -> UserId;
}

impl UserIdExtractor for UserId {
    fn user_id(&self) -> UserId {
        *self
    }
}
