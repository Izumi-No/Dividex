use crate::modules::identity::application::dtos::input::{
    ChangePasswordInput, DemoteInput, LoginInput, RefreshInput, RegisterInput, RemoveInput,
    RevokeInput,
};
use crate::modules::identity::application::dtos::output::{AuthTokens, UserView};
use crate::modules::identity::application::errors::ApplicationError;
use crate::modules::identity::application::handlers::auth_handler::{
    AccessTokenClaims, PasetoKeys, verify_access_token,
};
use crate::modules::identity::application::handlers::{AuthHandler, UserHandler};
use crate::modules::identity::application::ports::event_publisher::TransactionalEventPublisher;
use crate::modules::identity::application::ports::{
    EventPublisher, PasswordHasher, SessionRepository, UserRepository,
};
use crate::modules::identity::infrastructure::persistence::UnitOfWorkFactory;
use axum::{
    Router,
    extract::{Extension, Path, State},
    http::{HeaderMap, StatusCode},
    middleware,
    response::{IntoResponse, Json},
    routing::{get, post},
};
use garde::Validate;
use std::sync::Arc;

#[cfg(feature = "api-docs")]
use utoipa::IntoParams;

#[cfg(feature = "api-docs")]
#[derive(IntoParams)]
#[allow(dead_code)]
struct UserIdParam {
    #[param(example = "user_id")]
    user_id: String,
}

pub fn auth_routes<R, S, P, H>(
    auth_handler: Arc<AuthHandler<R, S, P, H>>,
    user_handler: Arc<UserHandler<R, P, H>>,
    uow_factory: Arc<UnitOfWorkFactory>,
    paseto_keys: Arc<PasetoKeys>,
) -> Router
where
    R: UserRepository + 'static,
    S: SessionRepository + 'static,
    P: TransactionalEventPublisher + 'static,
    H: PasswordHasher + 'static,
{
    Router::new()
        .route("/register", post(register::<R, P, H>))
        .route("/login", post(login::<R, S, P, H>))
        .route("/refresh", post(refresh::<R, S, P, H>))
        .route("/logout", post(logout::<R, S, P, H>))
        .layer(Extension(auth_handler))
        .layer(Extension(user_handler))
        .layer(Extension(uow_factory))
        .layer(Extension(paseto_keys))
}

pub fn user_routes<R, P, H>(
    handler: Arc<UserHandler<R, P, H>>,
    uow_factory: Arc<UnitOfWorkFactory>,
    paseto_keys: Arc<PasetoKeys>,
) -> Router
where
    R: UserRepository + 'static,
    P: TransactionalEventPublisher + 'static,
    H: PasswordHasher + 'static,
{
    Router::new()
        .route("/me", get(get_current_user::<R, P, H>))
        .route("/password", post(change_password::<R, P, H>))
        .route("/{user_id}/demote", post(demote_user::<R, P, H>))
        .route("/{user_id}", post(remove_user::<R, P, H>))
        .layer(axum::middleware::from_fn_with_state(
            paseto_keys,
            auth_middleware,
        ))
        .layer(Extension(handler))
        .layer(Extension(uow_factory))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/auth/register",
    request_body = RegisterInput,
    responses(
        (status = 201, description = "User registered", body = UserView),
        (status = 400, description = "Validation error"),
        (status = 409, description = "User already exists"),
        (status = 500, description = "Internal server error")
    ),
    tag = "auth"
))]
async fn register<R, P, H>(
    Extension(handler): Extension<Arc<UserHandler<R, P, H>>>,
    Extension(uow_factory): Extension<Arc<UnitOfWorkFactory>>,
    Json(payload): Json<RegisterInput>,
) -> Result<Json<UserView>, AppError>
where
    R: UserRepository,
    P: TransactionalEventPublisher,
    H: PasswordHasher,
{
    payload
        .validate(&())
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let mut uow = uow_factory.begin().await?;
    let user = handler.register_with_uow(payload, &mut uow).await?;
    uow.commit().await?;
    Ok(Json(user))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/auth/login",
    request_body = LoginInput,
    responses(
        (status = 200, description = "Login successful", body = AuthTokens),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Invalid credentials"),
        (status = 500, description = "Internal server error")
    ),
    tag = "auth"
))]
async fn login<R, S, P, H>(
    Extension(handler): Extension<Arc<AuthHandler<R, S, P, H>>>,
    Extension(uow_factory): Extension<Arc<UnitOfWorkFactory>>,
    Json(payload): Json<LoginInput>,
) -> Result<Json<AuthTokens>, AppError>
where
    R: UserRepository,
    S: SessionRepository,
    P: TransactionalEventPublisher,
    H: PasswordHasher,
{
    payload
        .validate(&())
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let mut uow = uow_factory.begin().await?;
    let tokens = handler.login_with_uow(payload, &mut uow).await?;
    uow.commit().await?;
    Ok(Json(tokens))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/auth/refresh",
    request_body = RefreshInput,
    responses(
        (status = 200, description = "Token refreshed", body = AuthTokens),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Invalid or expired token"),
        (status = 404, description = "Session not found"),
        (status = 500, description = "Internal server error")
    ),
    tag = "auth"
))]
async fn refresh<R, S, P, H>(
    Extension(handler): Extension<Arc<AuthHandler<R, S, P, H>>>,
    Extension(uow_factory): Extension<Arc<UnitOfWorkFactory>>,
    Json(payload): Json<RefreshInput>,
) -> Result<Json<AuthTokens>, AppError>
where
    R: UserRepository,
    S: SessionRepository,
    P: TransactionalEventPublisher,
    H: PasswordHasher,
{
    payload
        .validate(&())
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let mut uow = uow_factory.begin().await?;
    let tokens = handler.refresh_token_with_uow(payload, &mut uow).await?;
    uow.commit().await?;
    Ok(Json(tokens))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/auth/logout",
    request_body = RevokeInput,
    responses(
        (status = 204, description = "Logged out"),
        (status = 400, description = "Validation error"),
        (status = 404, description = "Session not found"),
        (status = 500, description = "Internal server error")
    ),
    tag = "auth"
))]
async fn logout<R, S, P, H>(
    Extension(handler): Extension<Arc<AuthHandler<R, S, P, H>>>,
    Extension(uow_factory): Extension<Arc<UnitOfWorkFactory>>,
    Json(payload): Json<RevokeInput>,
) -> Result<StatusCode, AppError>
where
    R: UserRepository,
    S: SessionRepository,
    P: TransactionalEventPublisher,
    H: PasswordHasher,
{
    payload
        .validate(&())
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let mut uow = uow_factory.begin().await?;
    handler.logout_with_uow(payload, &mut uow).await?;
    uow.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    get,
    path = "/users/me",
    responses(
        (status = 200, description = "Current user", body = UserView),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "User not found"),
        (status = 500, description = "Internal server error")
    ),
    security(("bearer_auth" = [])),
    tag = "users"
))]
async fn get_current_user<R, P, H>(
    Extension(claims): Extension<AccessTokenClaims>,
    Extension(handler): Extension<Arc<UserHandler<R, P, H>>>,
) -> Result<Json<UserView>, AppError>
where
    R: UserRepository,
    P: EventPublisher,
    H: PasswordHasher,
{
    let user = handler.get_user(claims.user_id).await?;
    Ok(Json(user))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/users/password",
    request_body = ChangePasswordInput,
    responses(
        (status = 204, description = "Password changed"),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Invalid current password"),
        (status = 500, description = "Internal server error")
    ),
    security(("bearer_auth" = [])),
    tag = "users"
))]
async fn change_password<R, P, H>(
    Extension(claims): Extension<AccessTokenClaims>,
    Extension(handler): Extension<Arc<UserHandler<R, P, H>>>,
    Extension(uow_factory): Extension<Arc<UnitOfWorkFactory>>,
    Json(payload): Json<ChangePasswordInput>,
) -> Result<StatusCode, AppError>
where
    R: UserRepository,
    P: TransactionalEventPublisher,
    H: PasswordHasher,
{
    payload
        .validate(&())
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let mut uow = uow_factory.begin().await?;
    handler
        .change_password_with_uow(claims.user_id, payload, &mut uow)
        .await?;
    uow.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/users/{user_id}/demote",
    params(UserIdParam),
    responses(
        (status = 204, description = "User demoted"),
        (status = 400, description = "Validation error"),
        (status = 403, description = "Cannot demote last admin"),
        (status = 404, description = "User not found"),
        (status = 500, description = "Internal server error")
    ),
    security(("bearer_auth" = [])),
    tag = "users"
))]
async fn demote_user<R, P, H>(
    Extension(_claims): Extension<AccessTokenClaims>,
    Extension(handler): Extension<Arc<UserHandler<R, P, H>>>,
    Extension(uow_factory): Extension<Arc<UnitOfWorkFactory>>,
    Path(target_user_id): Path<String>,
) -> Result<StatusCode, AppError>
where
    R: UserRepository,
    P: TransactionalEventPublisher,
    H: PasswordHasher,
{
    let input = DemoteInput {
        user_id: target_user_id,
    };
    input
        .validate(&())
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let active_admins = handler.count_active_admins().await?;
    let mut uow = uow_factory.begin().await?;
    handler
        .demote_user_with_uow(input, active_admins, &mut uow)
        .await?;
    uow.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/users/{user_id}",
    params(UserIdParam),
    responses(
        (status = 204, description = "User removed"),
        (status = 400, description = "Validation error"),
        (status = 403, description = "Cannot remove last admin"),
        (status = 404, description = "User not found"),
        (status = 500, description = "Internal server error")
    ),
    security(("bearer_auth" = [])),
    tag = "users"
))]
async fn remove_user<R, P, H>(
    Extension(_claims): Extension<AccessTokenClaims>,
    Extension(handler): Extension<Arc<UserHandler<R, P, H>>>,
    Extension(uow_factory): Extension<Arc<UnitOfWorkFactory>>,
    Path(target_user_id): Path<String>,
) -> Result<StatusCode, AppError>
where
    R: UserRepository,
    P: TransactionalEventPublisher,
    H: PasswordHasher,
{
    let input = RemoveInput {
        user_id: target_user_id,
    };
    input
        .validate(&())
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let active_admins = handler.count_active_admins().await?;
    let mut uow = uow_factory.begin().await?;
    handler
        .remove_user_with_uow(input, active_admins, &mut uow)
        .await?;
    uow.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn auth_middleware(
    State(paseto_keys): State<Arc<PasetoKeys>>,
    headers: HeaderMap,
    mut request: axum::http::Request<axum::body::Body>,
    next: middleware::Next,
) -> Result<axum::response::Response, AppError> {
    let auth_header = headers
        .get("Authorization")
        .and_then(|h| h.to_str().ok())
        .ok_or(AppError::Unauthorized)?;

    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or(AppError::Unauthorized)?;

    let claims = verify_access_token(token, &paseto_keys).map_err(|_| AppError::Unauthorized)?;

    request.extensions_mut().insert(claims);
    Ok(next.run(request).await)
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("unauthorized")]
    Unauthorized,
    #[error("forbidden")]
    Forbidden,
    #[error("not found")]
    NotFound,
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("internal error: {0}")]
    Internal(String),
    #[error("application error: {0}")]
    Application(#[from] ApplicationError),
}

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        let (status, message) = match self {
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized".into()),
            AppError::Forbidden => (StatusCode::FORBIDDEN, "forbidden".into()),
            AppError::NotFound => (StatusCode::NOT_FOUND, "not found".into()),
            AppError::Database(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
            AppError::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
            AppError::Application(e) => match e {
                ApplicationError::InvalidCredentials => {
                    (StatusCode::UNAUTHORIZED, "invalid credentials".into())
                }
                ApplicationError::UserNotFound => (StatusCode::NOT_FOUND, "user not found".into()),
                ApplicationError::UserAlreadyExists => {
                    (StatusCode::CONFLICT, "user already exists".into())
                }
                ApplicationError::InvalidToken => {
                    (StatusCode::UNAUTHORIZED, "invalid token".into())
                }
                ApplicationError::SessionNotFound => {
                    (StatusCode::NOT_FOUND, "session not found".into())
                }
                ApplicationError::SessionExpired => {
                    (StatusCode::UNAUTHORIZED, "session expired".into())
                }
                ApplicationError::LastAdmin => {
                    (StatusCode::FORBIDDEN, "cannot remove last admin".into())
                }
                ApplicationError::Validation(msg) => (StatusCode::BAD_REQUEST, msg),
                ApplicationError::Repository(e) => {
                    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
                }
                ApplicationError::PasswordHash(e) => {
                    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
                }
                ApplicationError::EventPublish(e) => {
                    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
                }
                ApplicationError::Domain(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
                ApplicationError::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
            },
        };

        (status, Json(serde_json::json!({ "error": message }))).into_response()
    }
}
