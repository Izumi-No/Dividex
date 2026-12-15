use crate::modules::billing::application::commands::{
    ConfirmBillCommand, CreateBillCommand, CreateBillInput, SettleBillCommand,
    UpdateBillSplitInput, UpdateBillSplitsCommand,
};
use crate::modules::billing::application::dtos::input::{
    GetMonthlyBalancesQuery, GetSpendingByCategoryQuery, ListBillsQuery,
};
use crate::modules::billing::application::errors::ApplicationError;
use crate::modules::billing::application::handlers::{
    BillCommandHandler, BillQueryHandler, BillTypeHandler,
};
use crate::modules::billing::application::ports::{
    BillRepository, BillTypeRepository, EventPublisher, HouseholdRepository, MemberRepository,
    OcrService, TransactionalEventPublisher,
};
use crate::modules::billing::domain::value_objects::{BillId, BillTypeId, BlameInfo};
use crate::modules::billing::infrastructure::persistence::BillingUnitOfWorkFactory;
use crate::modules::household::domain::value_objects::{HouseholdId, Period};
use crate::modules::identity::application::handlers::{AccessTokenClaims, PasetoKeys};
use crate::modules::identity::infrastructure::api::routes::auth_middleware;
use axum::{
    Router,
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    middleware,
    response::{IntoResponse, Json},
    routing::{get, post},
};
use garde::Validate;
use std::sync::Arc;
use uuid::Uuid;

pub fn billing_routes<B, BT, H, M, P, T, O>(
    command_handler: Arc<BillCommandHandler<B, BT, H, M, P, T, O>>,
    query_handler: Arc<BillQueryHandler<B, BT, H, M>>,
    bill_type_handler: Arc<BillTypeHandler<BT, P, T>>,
    uow_factory: Arc<BillingUnitOfWorkFactory>,
    paseto_keys: Arc<PasetoKeys>,
) -> Router
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    let state = BillingState {
        command_handler,
        query_handler,
        bill_type_handler,
        uow_factory,
    };

    Router::new()
        .route(
            "/bills",
            get(list_bills::<B, BT, H, M, P, T, O>).post(create_bill::<B, BT, H, M, P, T, O>),
        )
        .route("/bills/{id}", get(get_bill::<B, BT, H, M, P, T, O>))
        .route(
            "/bills/{id}/confirm",
            post(confirm_bill::<B, BT, H, M, P, T, O>),
        )
        .route(
            "/bills/{id}/settle",
            post(settle_bill::<B, BT, H, M, P, T, O>),
        )
        .route(
            "/bills/{id}/recalculate-splits",
            post(recalculate_splits::<B, BT, H, M, P, T, O>),
        )
        .route("/bill-types", get(list_bill_types::<B, BT, H, M, P, T, O>))
        .route(
            "/bill-types/{id}",
            get(get_bill_type::<B, BT, H, M, P, T, O>),
        )
        .route(
            "/billing/balances",
            get(get_monthly_balances::<B, BT, H, M, P, T, O>),
        )
        .route(
            "/billing/spending",
            get(get_spending_by_category::<B, BT, H, M, P, T, O>),
        )
        .with_state(state)
        .layer(middleware::from_fn_with_state(paseto_keys, auth_middleware))
}

pub struct BillingState<B, BT, H, M, P, T, O>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    pub command_handler: Arc<BillCommandHandler<B, BT, H, M, P, T, O>>,
    pub query_handler: Arc<BillQueryHandler<B, BT, H, M>>,
    pub bill_type_handler: Arc<BillTypeHandler<BT, P, T>>,
    pub uow_factory: Arc<BillingUnitOfWorkFactory>,
}

impl<B, BT, H, M, P, T, O> Clone for BillingState<B, BT, H, M, P, T, O>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    fn clone(&self) -> Self {
        Self {
            command_handler: Arc::clone(&self.command_handler),
            query_handler: Arc::clone(&self.query_handler),
            bill_type_handler: Arc::clone(&self.bill_type_handler),
            uow_factory: Arc::clone(&self.uow_factory),
        }
    }
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/api/v1/bills",
    request_body = crate::modules::billing::application::commands::CreateBillInput,
    responses(
        (status = 201, description = "Bill created", body = crate::modules::billing::application::dtos::output::BillView),
        (status = 400, description = "Validation error"),
        (status = 401, description = "Unauthorized")
    ),
    tag = "billing"
))]
pub async fn create_bill<B, BT, H, M, P, T, O>(
    State(state): State<BillingState<B, BT, H, M, P, T, O>>,
    Extension(claims): Extension<AccessTokenClaims>,
    Json(mut input): Json<CreateBillInput>,
) -> Result<impl IntoResponse, AppError>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    input.created_by = state
        .command_handler
        .member_id_for_user(claims.user_id)
        .await?;

    let cmd = CreateBillCommand::try_from_input(input, &[])?;

    let mut uow = state.uow_factory.begin().await?;
    let bill = state
        .command_handler
        .create_bill_with_uow(cmd, &mut uow)
        .await?;
    uow.commit().await?;

    Ok((StatusCode::CREATED, Json(bill)))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    get,
    path = "/api/v1/bills/{id}",
    responses(
        (status = 200, description = "Bill detail", body = crate::modules::billing::application::dtos::output::BillView),
        (status = 404, description = "Not found")
    ),
    tag = "billing"
))]
pub async fn get_bill<B, BT, H, M, P, T, O>(
    State(state): State<BillingState<B, BT, H, M, P, T, O>>,
    Path(id): Path<BillId>,
) -> Result<impl IntoResponse, AppError>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    let bill = state.query_handler.get_bill(id).await?;
    Ok(Json(bill))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/api/v1/bills/{id}/confirm",
    responses((status = 200, description = "Confirmed"), (status = 404, description = "Not found")),
    tag = "billing"
))]
pub async fn confirm_bill<B, BT, H, M, P, T, O>(
    State(state): State<BillingState<B, BT, H, M, P, T, O>>,
    Path(id): Path<BillId>,
    Extension(claims): Extension<AccessTokenClaims>,
) -> Result<impl IntoResponse, AppError>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    let member_id = state
        .command_handler
        .member_id_for_user(claims.user_id)
        .await?;
    let cmd = ConfirmBillCommand::try_from_input(id, member_id)?;
    let mut uow = state.uow_factory.begin().await?;
    state
        .command_handler
        .confirm_bill_with_uow(cmd, &mut uow)
        .await?;
    uow.commit().await?;
    Ok(StatusCode::OK)
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/api/v1/bills/{id}/settle",
    responses((status = 200, description = "Settled"), (status = 404, description = "Not found")),
    tag = "billing"
))]
pub async fn settle_bill<B, BT, H, M, P, T, O>(
    State(state): State<BillingState<B, BT, H, M, P, T, O>>,
    Path(id): Path<BillId>,
    Extension(claims): Extension<AccessTokenClaims>,
) -> Result<impl IntoResponse, AppError>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    let member_id = state
        .command_handler
        .member_id_for_user(claims.user_id)
        .await?;
    let cmd = SettleBillCommand::try_from_input(id, member_id)?;
    let mut uow = state.uow_factory.begin().await?;
    state
        .command_handler
        .settle_bill_with_uow(cmd, &mut uow)
        .await?;
    uow.commit().await?;
    Ok(StatusCode::OK)
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    post,
    path = "/api/v1/bills/{id}/recalculate-splits",
    responses((status = 200, description = "Splits recalculated"), (status = 404, description = "Not found")),
    tag = "billing"
))]
pub async fn recalculate_splits<B, BT, H, M, P, T, O>(
    State(state): State<BillingState<B, BT, H, M, P, T, O>>,
    Path(id): Path<BillId>,
    Extension(claims): Extension<AccessTokenClaims>,
    Json(input): Json<Vec<UpdateBillSplitInput>>,
) -> Result<impl IntoResponse, AppError>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    let member_id = state
        .command_handler
        .member_id_for_user(claims.user_id)
        .await?;

    // Get the bill to retrieve total_amount for split calculation
    let bill = state.query_handler.get_bill(id).await?;
    let total_amount = crate::modules::household::domain::value_objects::Money::from_cents(
        bill.total_amount.cents,
    );
    let blame = BlameInfo::new_manual(member_id);
    let cmd = UpdateBillSplitsCommand::try_from_input(id, input, total_amount, blame)?;

    let mut uow = state.uow_factory.begin().await?;
    state
        .command_handler
        .update_bill_splits_with_uow(cmd, &mut uow)
        .await?;
    uow.commit().await?;
    Ok(StatusCode::OK)
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    get,
    path = "/api/v1/bill-types",
    responses((status = 200, description = "Bill types")),
    tag = "billing"
))]
pub async fn list_bill_types<B, BT, H, M, P, T, O>(
    State(state): State<BillingState<B, BT, H, M, P, T, O>>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<impl IntoResponse, AppError>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    let household_id = query
        .get("household_id")
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or_else(|| AppError::Validation("household_id is required".to_string()))?;
    let bill_types = state
        .bill_type_handler
        .list_bill_types(HouseholdId::from(household_id))
        .await?;
    Ok(Json(bill_types))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    get,
    path = "/api/v1/bill-types/{id}",
    responses((status = 200, description = "Bill type")),
    tag = "billing"
))]
pub async fn get_bill_type<B, BT, H, M, P, T, O>(
    State(state): State<BillingState<B, BT, H, M, P, T, O>>,
    Path(id): Path<BillTypeId>,
) -> Result<impl IntoResponse, AppError>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    let bill_type = state.bill_type_handler.get_bill_type(id).await?;
    Ok(Json(bill_type))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    get,
    path = "/api/v1/households/{household_id}/monthly-balances",
    params(crate::modules::billing::application::dtos::input::GetMonthlyBalancesQuery),
    responses((status = 200, description = "Monthly balances")),
    tag = "billing"
))]
pub async fn get_monthly_balances<B, BT, H, M, P, T, O>(
    State(state): State<BillingState<B, BT, H, M, P, T, O>>,
    Query(query): Query<GetMonthlyBalancesQuery>,
) -> Result<impl IntoResponse, AppError>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    query
        .validate(&())
        .map_err(|e| AppError::Validation(e.to_string()))?;
    let balances = state
        .query_handler
        .get_monthly_balances(query.household_id, query.month)
        .await?;
    Ok(Json(balances))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    get,
    path = "/api/v1/households/{household_id}/spending-by-category",
    params(crate::modules::billing::application::dtos::input::GetSpendingByCategoryQuery),
    responses((status = 200, description = "Spending by category")),
    tag = "billing"
))]
pub async fn get_spending_by_category<B, BT, H, M, P, T, O>(
    State(state): State<BillingState<B, BT, H, M, P, T, O>>,
    Query(query): Query<GetSpendingByCategoryQuery>,
) -> Result<impl IntoResponse, AppError>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    query
        .validate(&())
        .map_err(|e| AppError::Validation(e.to_string()))?;
    let period = Period::new(query.period_start, query.period_end)
        .map_err(|e| AppError::Validation(e.to_string()))?;
    let spending = state
        .query_handler
        .get_spending_by_category(query.household_id, period)
        .await?;
    Ok(Json(spending))
}

#[cfg_attr(feature = "api-docs", utoipa::path(
    get,
    path = "/api/v1/bills",
    params(crate::modules::billing::application::dtos::input::ListBillsQuery),
    responses((status = 200, description = "Bills", body = Vec<crate::modules::billing::application::dtos::output::BillView>)),
    tag = "billing"
))]
pub async fn list_bills<B, BT, H, M, P, T, O>(
    State(state): State<BillingState<B, BT, H, M, P, T, O>>,
    Query(query): Query<ListBillsQuery>,
) -> Result<impl IntoResponse, AppError>
where
    B: BillRepository + Send + Sync + 'static,
    BT: BillTypeRepository + Send + Sync + 'static,
    H: HouseholdRepository + Send + Sync + 'static,
    M: MemberRepository + Send + Sync + 'static,
    P: EventPublisher + Send + Sync + 'static,
    T: TransactionalEventPublisher + Send + Sync + 'static,
    O: OcrService + Send + Sync + 'static,
{
    query
        .validate(&())
        .map_err(|e| AppError::Validation(e.to_string()))?;
    let filter = crate::modules::billing::domain::repositories::BillFilter {
        household_id: query.household_id,
        bill_type_id: query.bill_type_id,
        category: query.category.and_then(|c| c.parse().ok()),
        status: query.status.and_then(|s| s.parse().ok()),
        period_start: query.period_start,
        period_end: query.period_end,
        created_by: query.created_by,
        cursor: query.cursor.map(BillId::from),
        limit: query.limit.unwrap_or(20),
    };
    let bills = state.query_handler.list_bills(filter).await?;
    Ok(Json(bills))
}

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
                    ApplicationError::NotFound
                    | ApplicationError::ItemNotFound
                    | ApplicationError::SplitNotFound
                    | ApplicationError::BillTypeNotFound
                    | ApplicationError::HouseholdNotFound
                    | ApplicationError::MemberNotFound => StatusCode::NOT_FOUND,
                    ApplicationError::MemberAlreadyExists
                    | ApplicationError::LastAdmin
                    | ApplicationError::BillNotEditable(_) => StatusCode::CONFLICT,
                    ApplicationError::OcrConfidenceTooLow(_)
                    | ApplicationError::OcrProcessingFailed(_)
                    | ApplicationError::Validation(_) => StatusCode::BAD_REQUEST,
                    _ => StatusCode::INTERNAL_SERVER_ERROR,
                };
                (status, app_err.to_string())
            }
        };

        let body = serde_json::json!({ "error": message });
        (status, Json(body)).into_response()
    }
}

// Dummy OCR type is no longer required: all bill routes share the full state generic.
