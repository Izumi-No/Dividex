use std::sync::Arc;
use std::time::Duration as StdDuration;
use time::Duration;

use axum::{Router, middleware};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing::{Level, info};

#[cfg(feature = "observability")]
use backend::observability::{
    health::health_routes, init_metrics, init_tracing, metrics_middleware, shutdown_tracing,
};

#[cfg(feature = "observability")]
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};

#[cfg(feature = "config")]
use backend::config::settings::Settings;

use backend::modules::household::application::handlers::HouseholdHandler;
use backend::modules::identity::application::handlers::{AuthHandler, UserHandler};
use backend::modules::identity::application::ports::{
    event_publisher::TransactionalEventPublisher, vault::VaultClient,
};
use backend::modules::identity::infrastructure::api::routes::auth_middleware;
use backend::modules::identity::infrastructure::messaging::{
    ModuleStreamConfig, MultiModuleOutboxPublisher, MultiModuleOutboxPublisherConfig,
};
use backend::modules::identity::infrastructure::{
    Argon2PasswordHasher, OpenBaoClient, SqlxSessionRepository, SqlxUserRepository,
    UnitOfWorkFactory,
};

#[cfg(feature = "llm-vision")]
use backend::modules::billing::application::handlers::{
    BillCommandHandler, BillQueryHandler, BillTypeHandler,
};
#[cfg(feature = "llm-vision")]
use backend::modules::billing::infrastructure::{
    BillingUnitOfWorkFactory, EnhancedOcrConfig, EnhancedOcrServiceImpl, NemotronVisionClientImpl,
    SqlxBillRepository, TesseractOcrService,
    TransactionalEventPublisher as BillingTransactionalEventPublisher, ValkeyEventPublisher,
    ValkeyOcrCache, billing_routes,
};

use backend::modules::household::infrastructure::{
    SqlxHouseholdRepository, TransactionalEventPublisher as HouseholdTransactionalEventPublisher,
    ValkeyEventPublisher as HouseholdEventPublisher, household_routes,
};

use redis::aio::ConnectionManager;

fn main() -> anyhow::Result<()> {
    // Must run before worker threads are spawned: limits the number of glibc
    // malloc arenas so per-thread Argon2 buffers don't permanently inflate RSS.
    backend::runtime::tune_allocator();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(backend::runtime::worker_threads())
        .max_blocking_threads(backend::runtime::max_blocking_threads())
        .enable_all()
        .build()?;

    runtime.block_on(run())
}

async fn run() -> anyhow::Result<()> {
    // Load configuration
    #[cfg(feature = "config")]
    let _settings = Settings::new()?;

    // Initialize observability
    #[cfg(feature = "observability")]
    init_tracing("dividex-identity")?;
    #[cfg(feature = "observability")]
    init_metrics();

    // Setup tracing for non-observability builds
    #[cfg(not(feature = "observability"))]
    {
        let subscriber = tracing_subscriber::FmtSubscriber::builder()
            .with_max_level(Level::INFO)
            .finish();
        tracing::subscriber::set_global_default(subscriber)?;
    }

    // Get configuration values
    let database_url = get_database_url();
    let database_max_connections = get_database_max_connections();
    let valkey_url = get_valkey_url();
    let valkey_stream_name = get_valkey_stream_name();
    let _valkey_max_retries = get_valkey_max_retries();
    let _valkey_base_backoff_ms = get_valkey_base_backoff_ms();
    let access_token_ttl = get_access_token_ttl();
    let refresh_token_ttl = get_refresh_token_ttl();
    let server_addr = get_server_addr();

    info!("Connecting to PostgreSQL...");
    let pg_pool = PgPoolOptions::new()
        .max_connections(database_max_connections)
        .min_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .idle_timeout(std::time::Duration::from_secs(600))
        .max_lifetime(std::time::Duration::from_secs(1800))
        .connect(&database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&pg_pool).await?;
    info!(
        "PostgreSQL connected and migrations applied (max_connections={})",
        database_max_connections
    );

    info!("Connecting to Valkey...");
    let valkey_client = redis::Client::open(valkey_url.clone())?;
    let valkey_manager = ConnectionManager::new(valkey_client).await?;
    info!("Valkey connected");

    info!("Connecting to OpenBao...");
    let vault_client = OpenBaoClient::from_env().await?;
    let paseto_keys = Arc::new(vault_client.get_paseto_keys().await?);
    info!("PASETO keys loaded from OpenBao");

    let user_repo = Arc::new(SqlxUserRepository::new(pg_pool.clone()));
    let session_repo = Arc::new(SqlxSessionRepository::new(pg_pool.clone()));

    // Create transactional event publisher for outbox pattern
    let transactional_publisher = Arc::new(
        backend::modules::identity::infrastructure::messaging::TransactionalEventPublisher::new(
            pg_pool.clone(),
        ),
    ) as Arc<dyn TransactionalEventPublisher>;

    // Create UnitOfWork factory
    let uow_factory = Arc::new(UnitOfWorkFactory::new(pg_pool.clone()));

    let hasher = Arc::new(Argon2PasswordHasher::new());

    let auth_handler = Arc::new(AuthHandler::new(
        user_repo.clone(),
        session_repo.clone(),
        transactional_publisher.clone(),
        hasher.clone(),
        access_token_ttl,
        refresh_token_ttl,
        (*paseto_keys).clone(),
    ));

    let user_handler = Arc::new(UserHandler::new(user_repo, transactional_publisher, hasher));

    // Start multi-module outbox publisher as background task
    let multi_module_outbox_publisher = MultiModuleOutboxPublisher::new(
        pg_pool.clone(),
        valkey_manager,
        vec![
            ModuleStreamConfig {
                module: "identity".to_string(),
                stream_name: valkey_stream_name,
            },
            ModuleStreamConfig {
                module: "household".to_string(),
                stream_name: "household:events".to_string(),
            },
            ModuleStreamConfig {
                module: "billing".to_string(),
                stream_name: "billing:events".to_string(),
            },
        ],
    )
    .with_config(MultiModuleOutboxPublisherConfig {
        poll_interval: StdDuration::from_secs(1),
        batch_size: 100,
        max_attempts: 10,
        prune_interval: StdDuration::from_secs(300),
        prune_retention: StdDuration::from_secs(3600),
        prune_batch_size: 10_000,
    });
    let _outbox_handle = multi_module_outbox_publisher.start();
    info!("Multi-module outbox publisher started for identity, household, and billing");

    // Create main router
    let mut app = Router::new()
        .nest(
            "/auth",
            backend::modules::identity::infrastructure::auth_routes(
                auth_handler.clone(),
                user_handler.clone(),
                uow_factory.clone(),
                paseto_keys.clone(),
            ),
        )
        .nest(
            "/users",
            backend::modules::identity::infrastructure::user_routes(
                user_handler.clone(),
                uow_factory,
                paseto_keys.clone(),
            ),
        );

    // ===== HOUSEHOLD MODULE =====
    info!("Initializing Household module...");
    let household_repo = Arc::new(SqlxHouseholdRepository::new(pg_pool.clone()));

    // Household Event Publisher (for non-transactional publishing)
    let household_event_publisher = Arc::new(
        HouseholdEventPublisher::new(&valkey_url, "household:events".to_string(), 3, 100).await?,
    );

    // Household Transactional Event Publisher (for outbox pattern within transactions)
    let household_transactional_publisher =
        Arc::new(HouseholdTransactionalEventPublisher::new(pg_pool.clone()));

    let household_handler = Arc::new(HouseholdHandler::new(
        household_repo.clone(),
        household_repo.clone(), // MemberRepository
        household_event_publisher,
        household_transactional_publisher,
    ));
    app = app.nest(
        "/api/v1/households",
        household_routes()
            .with_state(household_handler)
            .layer(middleware::from_fn_with_state(
                paseto_keys.clone(),
                auth_middleware,
            )),
    );
    info!("Household module initialized");

    // ===== BILLING MODULE (llm-vision feature) =====
    #[cfg(feature = "llm-vision")]
    {
        info!("Initializing Billing module...");

        // Load billing config (llm-vision implies the `config` feature)
        let billing_config = Settings::new()?.billing;

        // OCR Services
        let tesseract = Arc::new(TesseractOcrService::new());
        let nemotron = Arc::new(NemotronVisionClientImpl::new(
            billing_config.llm_vision.base_url,
            billing_config.llm_vision.api_key,
            billing_config.llm_vision.model,
        ));
        let cache = Arc::new(ValkeyOcrCache::new(&valkey_url).await?);

        let enhanced_ocr_config = EnhancedOcrConfig {
            confidence_threshold: billing_config.llm_vision.confidence_threshold,
            ocr_weight: billing_config.llm_vision.ocr_weight,
            nemotron_weight: billing_config.llm_vision.nemotron_weight,
            auto_create_threshold: billing_config.llm_vision.auto_create_threshold,
            cache_ttl_hours: billing_config.cache.ttl_hours,
        };
        let enhanced_ocr = Arc::new(EnhancedOcrServiceImpl::new(
            tesseract,
            nemotron,
            cache,
            enhanced_ocr_config.confidence_threshold,
            enhanced_ocr_config.ocr_weight,
            enhanced_ocr_config.nemotron_weight,
            enhanced_ocr_config.auto_create_threshold,
        ));

        // Billing Event Publisher (for non-transactional publishing)
        let billing_event_publisher = Arc::new(
            ValkeyEventPublisher::new(&valkey_url, "billing:events".to_string(), 3, 100).await?,
        );

        // Billing Transactional Event Publisher (for outbox pattern within transactions)
        let billing_transactional_publisher =
            Arc::new(BillingTransactionalEventPublisher::new(pg_pool.clone()));

        // Repositories
        let bill_repo = Arc::new(SqlxBillRepository::new(pg_pool.clone()));
        let billing_uow_factory = Arc::new(BillingUnitOfWorkFactory::new(pg_pool.clone()));

        // Handlers
        let bill_command_handler = Arc::new(BillCommandHandler::new(
            bill_repo.clone(),
            bill_repo.clone(), // BillTypeRepository
            household_repo.clone(),
            household_repo.clone(), // MemberRepository
            billing_event_publisher.clone(),
            billing_transactional_publisher.clone(),
            enhanced_ocr.clone(),
        ));

        let bill_query_handler = Arc::new(BillQueryHandler::new(
            bill_repo.clone(),
            bill_repo.clone(), // BillTypeRepository
            household_repo.clone(),
            household_repo.clone(), // MemberRepository
        ));

        let bill_type_handler = Arc::new(BillTypeHandler::new(
            bill_repo.clone(), // BillTypeRepository
            billing_event_publisher.clone(),
            billing_transactional_publisher.clone(),
        ));

        // Add billing routes with concrete types
        app = app.nest(
            "/api/v1",
            billing_routes(
                bill_command_handler,
                bill_query_handler,
                bill_type_handler,
                billing_uow_factory,
                paseto_keys.clone(),
            ),
        );
        info!("Billing module initialized");
    }

    // Add observability layers
    #[cfg(feature = "observability")]
    {
        let trace_layer = TraceLayer::new_for_http()
            .make_span_with(DefaultMakeSpan::new().include_headers(true))
            .on_response(DefaultOnResponse::new().level(Level::INFO));

        // Create a separate connection manager for health checks
        let health_valkey_client = redis::Client::open(valkey_url.clone())?;
        let health_valkey = redis::aio::ConnectionManager::new(health_valkey_client).await?;

        app = app
            .merge(health_routes(
                Arc::new(pg_pool.clone()),
                Arc::new(health_valkey),
                Arc::new(vault_client),
            ))
            .layer(trace_layer)
            .layer(axum::middleware::from_fn(metrics_middleware));
    }

    #[cfg(feature = "api-docs")]
    {
        use axum::routing::get;
        use utoipa::OpenApi;

        #[derive(OpenApi)]
        #[openapi(
            paths(
                backend::modules::identity::infrastructure::api::routes::register,
                backend::modules::identity::infrastructure::api::routes::login,
                backend::modules::identity::infrastructure::api::routes::refresh,
                backend::modules::identity::infrastructure::api::routes::logout,
                backend::modules::identity::infrastructure::api::routes::get_current_user,
                backend::modules::identity::infrastructure::api::routes::change_password,
                backend::modules::identity::infrastructure::api::routes::demote_user,
                backend::modules::identity::infrastructure::api::routes::remove_user,
                backend::modules::household::infrastructure::api::routes::household_routes::create_household,
                backend::modules::household::infrastructure::api::routes::household_routes::get_my_household,
                backend::modules::household::infrastructure::api::routes::household_routes::get_household,
                backend::modules::household::infrastructure::api::routes::household_routes::list_households,
                backend::modules::household::infrastructure::api::routes::household_routes::update_household_name,
                backend::modules::household::infrastructure::api::routes::household_routes::add_member,
                backend::modules::household::infrastructure::api::routes::household_routes::remove_member,
                backend::modules::household::infrastructure::api::routes::household_routes::update_member_weight,
            ),
            components(schemas(
                backend::modules::identity::application::dtos::input::RegisterInput,
                backend::modules::identity::application::dtos::input::LoginInput,
                backend::modules::identity::application::dtos::input::RefreshInput,
                backend::modules::identity::application::dtos::input::RevokeInput,
                backend::modules::identity::application::dtos::input::ChangePasswordInput,
                backend::modules::identity::application::dtos::input::DemoteInput,
                backend::modules::identity::application::dtos::input::RemoveInput,
                backend::modules::identity::application::dtos::output::AuthTokens,
                backend::modules::identity::application::dtos::output::UserView,
                backend::modules::household::application::dtos::input::CreateHouseholdInput,
                backend::modules::household::application::dtos::input::AddMemberInput,
                backend::modules::household::application::dtos::input::UpdateMemberWeightInput,
                backend::modules::household::application::dtos::input::UpdateHouseholdNameInput,
                backend::modules::household::application::dtos::output::HouseholdView,
                backend::modules::household::application::dtos::output::HouseholdDetailView,
                backend::modules::household::application::dtos::output::MemberView,
            )),
            tags(
                (name = "auth", description = "Authentication endpoints"),
                (name = "users", description = "User management endpoints"),
                (name = "Households", description = "Household management endpoints"),
            )
        )]
        struct ApiDoc;

        let openapi = ApiDoc::openapi();

        // Serve OpenAPI JSON at /api-docs/openapi.json
        app = app.route(
            "/api-docs/openapi.json",
            get(move || async move { axum::Json(openapi.clone()) }),
        );

        // Note: Swagger UI integration requires utoipa-swagger-ui with proper axum support
        // For now, just serve the OpenAPI JSON spec
    }

    let listener = TcpListener::bind(&server_addr).await?;
    info!("Server listening on http://{}", server_addr);

    let server = axum::serve(listener, app);

    // Graceful shutdown
    tokio::select! {
        result = server => {
            result?;
        }
        _ = tokio::signal::ctrl_c() => {
            info!("Shutting down gracefully...");
        }
    }

    #[cfg(feature = "observability")]
    shutdown_tracing();

    Ok(())
}

// Configuration helper functions
#[cfg(feature = "config")]
fn get_database_url() -> String {
    Settings::new().unwrap().database_url().to_string()
}

#[cfg(not(feature = "config"))]
fn get_database_url() -> String {
    std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@127.0.0.1:5432/postgres".to_string())
}

/// Maximum number of PostgreSQL connections held by the pool.
#[cfg(feature = "config")]
fn get_database_max_connections() -> u32 {
    Settings::new().unwrap().database.max_connections
}

#[cfg(not(feature = "config"))]
fn get_database_max_connections() -> u32 {
    std::env::var("DATABASE_MAX_CONNECTIONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10)
}

#[cfg(feature = "config")]
fn get_valkey_url() -> String {
    Settings::new().unwrap().valkey_url().to_string()
}

#[cfg(not(feature = "config"))]
fn get_valkey_url() -> String {
    std::env::var("VALKEY_URL").unwrap_or_else(|_| "redis://:valkey@127.0.0.1:6379".to_string())
}

#[cfg(feature = "config")]
fn get_valkey_stream_name() -> String {
    Settings::new().unwrap().valkey.stream_name.clone()
}

#[cfg(not(feature = "config"))]
fn get_valkey_stream_name() -> String {
    "identity:events".to_string()
}

#[cfg(feature = "config")]
fn get_valkey_max_retries() -> u32 {
    Settings::new().unwrap().valkey.max_retries
}

#[cfg(not(feature = "config"))]
fn get_valkey_max_retries() -> u32 {
    3
}

#[cfg(feature = "config")]
fn get_valkey_base_backoff_ms() -> u64 {
    Settings::new().unwrap().valkey.base_backoff_ms
}

#[cfg(not(feature = "config"))]
fn get_valkey_base_backoff_ms() -> u64 {
    100
}

#[cfg(feature = "config")]
fn get_access_token_ttl() -> Duration {
    Settings::new().unwrap().access_token_ttl()
}

#[cfg(not(feature = "config"))]
fn get_access_token_ttl() -> Duration {
    Duration::seconds(15 * 60)
}

#[cfg(feature = "config")]
fn get_refresh_token_ttl() -> Duration {
    Settings::new().unwrap().refresh_token_ttl()
}

#[cfg(not(feature = "config"))]
fn get_refresh_token_ttl() -> Duration {
    Duration::seconds(7 * 24 * 60 * 60)
}

#[cfg(feature = "config")]
fn get_server_addr() -> String {
    let s = Settings::new().unwrap();
    format!("{}:{}", s.server.host, s.server.port)
}

#[cfg(not(feature = "config"))]
fn get_server_addr() -> String {
    "0.0.0.0:3000".to_string()
}
