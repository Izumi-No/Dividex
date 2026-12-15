# Dividex — Modular Monolith Architecture

> **Princípio**: Módulos isolados com contratos explícitos, comunicação via eventos de domínio, deploy único, evolução independente.

---

## Módulos (Bounded Contexts)

```
apps/api/src/
├── modules/
│   ├── identity/              # 🔐 Identidade & Autenticação
│   │   ├── domain/
│   │   │   ├── aggregates/
│   │   │   │   └── user.rs            # User (credentials, profile)
│   │   │   ├── value_objects/
│   │   │   │   ├── email.rs
│   │   │   │   ├── password_hash.rs
│   │   │   │   ├── user_id.rs
│   │   │   │   └── role.rs
│   │   │   ├── repositories/
│   │   │   │   └── user_repository.rs
│   │   │   ├── services/
│   │   │   │   ├── password_hasher.rs
│   │   │   │   └── token_generator.rs
│   │   │   └── events/
│   │   │       ├── user_registered.rs
│   │   │       ├── user_authenticated.rs
│   │   │       └── password_changed.rs
│   │   ├── application/
│   │   │   ├── commands/
│   │   │   │   ├── register_user.rs
│   │   │   │   ├── authenticate.rs
│   │   │   │   ├── refresh_token.rs
│   │   │   │   ├── change_password.rs
│   │   │   │   └── revoke_sessions.rs
│   │   │   ├── queries/
│   │   │   │   ├── get_user.rs
│   │   │   │   └── validate_token.rs
│   │   │   └── ports/
│   │   │       ├── user_repository_port.rs
│   │   │       ├── token_store_port.rs
│   │   │       └── password_hasher_port.rs
│   │   └── infrastructure/
│   │       ├── persistence/
│   │       │   └── user_repository_impl.rs
│   │       ├── auth/
│   │       │   ├── jwt_token_store.rs
│   │       │   ├── argon2_hasher.rs
│   │       │   └── jwt_service.rs
│   │       └── http/
│   │           └── auth_routes.rs
│   │
│   ├── authorization/         # 🛡️ Autorização & Políticas
│   │   ├── domain/
│   │   │   ├── aggregates/
│   │   │   │   └── permission_set.rs
│   │   │   ├── value_objects/
│   │   │   │   ├── permission.rs
│   │   │   │   ├── resource.rs
│   │   │   │   └── action.rs
│   │   │   ├── services/
│   │   │   │   └── policy_evaluator.rs
│   │   │   └── events/
│   │   │       └── permission_granted.rs
│   │   ├── application/
│   │   │   ├── commands/
│   │   │   │   ├── grant_permission.rs
│   │   │   │   └── revoke_permission.rs
│   │   │   ├── queries/
│   │   │   │   └── check_permission.rs
│   │   │   └── ports/
│   │   │       └── policy_repository_port.rs
│   │   └── infrastructure/
│   │       ├── persistence/
│   │       │   └── policy_repository_impl.rs
│   │       └── middleware/
│   │           └── authorization_middleware.rs
│   │
│   ├── household/             # 🏠 Gestão da Casa & Membros
│   │   ├── domain/
│   │   │   ├── aggregates/
│   │   │   │   ├── household.rs
│   │   │   │   └── membership.rs        # User + Role + Weight na casa
│   │   │   ├── entities/
│   │   │   │   └── invitation.rs
│   │   │   ├── value_objects/
│   │   │   │   ├── household_id.rs
│   │   │   │   ├── household_name.rs
│   │   │   │   ├── member_role.rs       # Admin, Member
│   │   │   │   └── split_weight.rs
│   │   │   ├── repositories/
│   │   │   │   ├── household_repository.rs
│   │   │   │   └── membership_repository.rs
│   │   │   ├── services/
│   │   │   │   └── household_domain_service.rs
│   │   │   └── events/
│   │   │       ├── household_created.rs
│   │   │       ├── member_invited.rs
│   │   │       ├── member_joined.rs
│   │   │       ├── member_role_changed.rs
│   │   │       └── member_weight_changed.rs
│   │   ├── application/
│   │   │   ├── commands/
│   │   │   │   ├── create_household.rs
│   │   │   │   ├── invite_member.rs
│   │   │   │   ├── accept_invitation.rs
│   │   │   │   ├── update_member_role.rs
│   │   │   │   ├── update_member_weight.rs
│   │   │   │   └── remove_member.rs
│   │   │   ├── queries/
│   │   │   │   ├── get_household.rs
│   │   │   │   ├── list_members.rs
│   │   │   │   └── get_my_household.rs
│   │   │   └── ports/
│   │   │       ├── household_repository_port.rs
│   │   │       └── membership_repository_port.rs
│   │   └── infrastructure/
│   │       ├── persistence/
│   │       │   ├── household_repository_impl.rs
│   │       │   └── membership_repository_impl.rs
│   │       └── http/
│   │           └── household_routes.rs
│   │
│   ├── billing/               # 💰 Contas, Itens, Rateios
│   │   ├── domain/
│   │   │   ├── aggregates/
│   │   │   │   ├── bill.rs
│   │   │   │   └── bill_type.rs
│   │   │   ├── entities/
│   │   │   │   ├── bill_item.rs
│   │   │   │   └── bill_split.rs
│   │   │   ├── value_objects/
│   │   │   │   ├── bill_id.rs
│   │   │   │   ├── bill_status.rs       # Draft, Confirmed, Settled
│   │   │   │   ├── bill_category.rs     # Mercado, Energia, IPTU, Internet, Agua
│   │   │   │   ├── item_category.rs
│   │   │   │   ├── money.rs             # BRL em centavos
│   │   │   │   ├── period.rs
│   │   │   │   └── split_weight.rs
│   │   │   ├── repositories/
│   │   │   │   ├── bill_repository.rs
│   │   │   │   ├── bill_type_repository.rs
│   │   │   │   ├── bill_item_repository.rs
│   │   │   │   └── bill_split_repository.rs
│   │   │   ├── services/
│   │   │   │   ├── bill_domain_service.rs
│   │   │   │   ├── split_calculator.rs
│   │   │   │   └── ocr_parser.rs
│   │   │   └── events/
│   │   │       ├── bill_created.rs
│   │   │       ├── bill_confirmed.rs
│   │   │       ├── bill_settled.rs
│   │   │       ├── bill_split_recalculated.rs
│   │   │       └── bill_type_created.rs
│   │   ├── application/
│   │   │   ├── commands/
│   │   │   │   ├── create_bill.rs
│   │   │   │   ├── create_bill_from_ocr.rs
│   │   │   │   ├── confirm_bill.rs
│   │   │   │   ├── settle_bill.rs
│   │   │   │   ├── update_bill_splits.rs
│   │   │   │   ├── recalculate_splits.rs
│   │   │   │   ├── create_bill_type.rs
│   │   │   │   ├── update_bill_type.rs
│   │   │   │   └── delete_bill_type.rs
│   │   │   ├── queries/
│   │   │   │   ├── get_bill.rs
│   │   │   │   ├── list_bills.rs
│   │   │   │   ├── get_monthly_balances.rs
│   │   │   │   ├── get_spending_by_category.rs
│   │   │   │   └── list_bill_types.rs
│   │   │   └── ports/
│   │   │       ├── bill_repository_port.rs
│   │   │       ├── bill_type_repository_port.rs
│   │   │       ├── ocr_service_port.rs
│   │   │       └── membership_port.rs       # Interface para módulo household
│   │   └── infrastructure/
│   │       ├── persistence/
│   │       │   ├── bill_repository_impl.rs
│   │   │   ├── bill_type_repository_impl.rs
│   │   │   ├── bill_item_repository_impl.rs
│   │   │   └── bill_split_repository_impl.rs
│   │       ├── external/
│   │       │   ├── tesseract_ocr.rs
│   │       │   └── api_ocr.rs
│   │       └── http/
│   │           ├── bill_routes.rs
│   │           └── bill_type_routes.rs
│   │
│   ├── iot/                   # 📡 Dispositivos & Telemetria
│   │   ├── domain/
│   │   │   ├── aggregates/
│   │   │   │   └── device.rs
│   │   │   ├── entities/
│   │   │   │   └── reading.rs
│   │   │   ├── value_objects/
│   │   │   │   ├── device_id.rs
│   │   │   │   ├── device_type.rs         # Shower, Area, Custom
│   │   │   │   ├── device_location.rs
│   │   │   │   ├── sensor_reading.rs
│   │   │   │   └── session_id.rs
│   │   │   ├── repositories/
│   │   │   │   ├── device_repository.rs
│   │   │   │   └── reading_repository.rs
│   │   │   ├── services/
│   │   │   │   ├── iot_domain_service.rs
│   │   │   │   └── usage_analyzer.rs
│   │   │   └── events/
│   │   │       ├── device_registered.rs
│   │   │       ├── device_assigned.rs
│   │   │       ├── readings_received.rs
│   │   │       └── session_completed.rs
│   │   ├── application/
│   │   │   ├── commands/
│   │   │   │   ├── register_device.rs
│   │   │   │   ├── assign_device_to_user.rs
│   │   │   │   ├── ingest_readings.rs
│   │   │   │   └── complete_session.rs
│   │   │   ├── queries/
│   │   │   │   ├── get_device.rs
│   │   │   │   ├── list_devices.rs
│   │   │   │   ├── get_device_readings.rs
│   │   │   │   ├── get_hourly_aggregates.rs
│   │   │   │   ├── get_daily_aggregates.rs
│   │   │   │   └── get_usage_by_user.rs
│   │   │   └── ports/
│   │   │       ├── device_repository_port.rs
│   │   │       ├── reading_repository_port.rs
│   │   │       └── membership_port.rs       # Interface para módulo household
│   │   └── infrastructure/
│   │       ├── persistence/
│   │       │   ├── timescale_device_repository_impl.rs
│   │       │   ├── timescale_reading_repository_impl.rs
│   │       │   └── timescale_aggregate_repository_impl.rs
│   │       ├── external/
│   │       │   └── mqtt_subscriber.rs
│   │       └── http/
│   │           └── iot_routes.rs
│   │
│   └── notifications/         # 🔔 Notificações (futuro)
│       ├── domain/
│       ├── application/
│       └── infrastructure/
│
├── shared/                    # 📦 Kernel Compartilhado (apenas tipos puros)
│   ├── kernel/
│   │   ├── value_objects/
│   │   │   ├── uuid.rs
│   │   │   ├── timestamp.rs
│   │   │   └── result.rs
│   │   ├── events/
│   │   │   ├── domain_event.rs
│   │   │   └── event_publisher.rs
│   │   ├── cqrs/
│   │   │   ├── command.rs
│   │   │   ├── query.rs
│   │   │   └── handler.rs
│   │   └── errors/
│   │       ├── domain_error.rs
│   │       └── application_error.rs
│   │
│   └── ports/                 # Ports transversais
│       ├── unit_of_work.rs
│       ├── cache_port.rs
│       ├── queue_port.rs
│       └── clock.rs
│
├── config/
│   └── settings.rs
│
├── di/
│   └── container.rs           # Composition root
│
└── main.rs
```

---

## Regras de Comunicação entre Módulos

### 1. **Nunca** importe domain de outro módulo diretamente
```rust
// ❌ ERRADO - Coupling forte
use modules::household::domain::aggregates::Household;

// ✅ CORRETO - Via port/interface
use modules::billing::application::ports::MembershipPort;
```

### 2. **Ports** definem contratos (traits) que outros módulos implementam

```rust
// modules/billing/application/ports/membership_port.rs
#[async_trait]
pub trait MembershipPort: Send + Sync {
    async fn get_member_weight(&self, household_id: Uuid, user_id: Uuid) -> Result<SplitWeight, ApplicationError>;
    async fn list_members(&self, household_id: Uuid) -> Result<Vec<MemberInfo>, ApplicationError>;
    async fn is_admin(&self, household_id: Uuid, user_id: Uuid) -> Result<bool, ApplicationError>;
}

#[derive(Debug, Clone)]
pub struct MemberInfo {
    pub user_id: Uuid,
    pub name: String,
    pub weight: SplitWeight,
    pub role: MemberRole,
}
```

### 3. **Eventos de domínio** para comunicação assíncrona

```rust
// modules/household/domain/events/member_weight_changed.rs
#[derive(Debug, Clone, Serialize)]
pub struct MemberWeightChanged {
    pub household_id: Uuid,
    pub user_id: Uuid,
    pub old_weight: SplitWeight,
    pub new_weight: SplitWeight,
    pub changed_by: Uuid,
    pub occurred_at: DateTime<Utc>,
}

// modules/billing/application/handlers/household_event_handler.rs
pub struct HouseholdEventHandler {
    billing_service: BillingService,
}

#[async_trait]
impl EventHandler<MemberWeightChanged> for HouseholdEventHandler {
    async fn handle(&self, event: MemberWeightChanged) -> Result<(), ApplicationError> {
        // Recalcular splits de contas em aberto (draft)
        self.billing_service.recalculate_draft_splits(event.household_id).await
    }
}
```

---

## Dependency Graph

```
                    ┌─────────────────┐
                    │   HTTP Routes   │
                    └────────┬────────┘
                             │
         ┌───────────────────┼───────────────────┐
         ▼                   ▼                   ▼
    ┌─────────┐         ┌─────────┐         ┌─────────┐
    │ Identity│         │ Household│         │ Billing │
    │ Module  │         │ Module  │         │ Module  │
    └────┬────┘         └────┬────┘         └────┬────┘
         │                   │                   │
         │         ┌─────────┴─────────┐        │
         │         ▼                   ▼        │
         │  ┌─────────┐           ┌─────────┐    │
         │  │Authorization    │    │   IoT   │    │
         │  │ Module        │    │ Module  │    │
         │  └───────────────┘    └────┬────┘    │
         │                            │          │
         └────────────────────────────┼──────────┘
                                      ▼
                           ┌─────────────────────┐
                           │   Shared Kernel     │
                           │  (Value Objects,    │
                           │   Events, Ports,    │
                           │   Errors, CQRS)     │
                           └─────────────────────┘
```

---

## Shared Kernel (O que PODE ser compartilhado)

```rust
// shared/kernel/value_objects/uuid.rs
pub type Uuid = uuid::Uuid;

// shared/kernel/value_objects/timestamp.rs
pub type Timestamp = chrono::DateTime<chrono::Utc>;

// shared/kernel/value_objects/money.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money { cents: i64 }

// shared/kernel/value_objects/weight.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weight { basis_points: u32 } // 0-10000

// shared/kernel/events/domain_event.rs
pub trait DomainEvent: Send + Sync + std::fmt::Debug {
    fn event_type(&self) -> &'static str;
    fn aggregate_id(&self) -> Uuid;
    fn occurred_at(&self) -> Timestamp;
}

// shared/kernel/events/event_publisher.rs
#[async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, event: Box<dyn DomainEvent>) -> Result<(), ApplicationError>;
}

// shared/kernel/cqrs/command.rs
pub trait Command: Send + Sync + std::fmt::Debug {}

// shared/kernel/cqrs/query.rs
pub trait Query: Send + Sync + std::fmt::Debug {}

// shared/kernel/errors/domain_error.rs
#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("Business rule violation: {0}")]
    BusinessRule(String),
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Concurrency conflict: {0}")]
    ConcurrencyConflict(String),
}

// shared/kernel/ports/unit_of_work.rs
#[async_trait]
pub trait UnitOfWork: Send + Sync {
    async fn begin(&self) -> Result<Transaction, ApplicationError>;
    async fn commit(&self, tx: Transaction) -> Result<(), ApplicationError>;
    async fn rollback(&self, tx: Transaction) -> Result<(), ApplicationError>;
}
```

---

## Exemplo: Create Bill Use Case (Billing Module)

```rust
// modules/billing/application/commands/create_bill.rs
use modules::shared::kernel::{Command, Money, Weight, Period};
use modules::household::application::ports::MembershipPort;

#[derive(Debug, Clone)]
pub struct CreateBillCommand {
    pub household_id: Uuid,
    pub bill_type_id: Uuid,
    pub period: Period,
    pub total_amount: Money,
    pub notes: Option<String>,
    pub items: Vec<CreateBillItemCommand>,
    pub created_by: Uuid,
}

pub struct CreateBillUseCase<U: UnitOfWork> {
    uow: U,
    bill_repo: BillRepository,
    bill_type_repo: BillTypeRepository,
    membership_port: MembershipPort,  // ← Port do módulo Household
    event_publisher: EventPublisher,
    ocr_service: Option<Box<dyn OcrService>>,
}

impl<U: UnitOfWork> CreateBillUseCase<U> {
    pub async fn execute(&self, cmd: CreateBillCommand) -> Result<Bill, ApplicationError> {
        // 1. Validar bill_type
        let bill_type = self.bill_type_repo.find_by_id(cmd.bill_type_id).await?
            .ok_or(ApplicationError::BillTypeNotFound)?;

        // 2. Buscar membros via PORT (não importa implementação)
        let members = self.membership_port.list_members(cmd.household_id).await?;

        // 3. Calcular splits usando pesos dos membros
        let splits = SplitCalculator::calculate_from_defaults(
            cmd.total_amount,
            &members,
        )?;

        // 4. Criar aggregate
        let mut bill = Bill::create_draft(
            cmd.household_id,
            cmd.bill_type_id,
            cmd.period,
            cmd.total_amount,
            cmd.notes,
            cmd.created_by,
            items,
            splits,
        )?;

        // 5. Persistir + publicar eventos
        async with self.uow.begin() {
            self.bill_repo.save(&bill).await?;
        }.await?;

        for event in bill.take_events() {
            self.event_publisher.publish(event).await?;
        }

        Ok(bill)
    }
}
```

---

## Implementação do Port (Household Module → Billing)

```rust
// modules/household/infrastructure/persistence/membership_port_impl.rs
use modules::billing::application::ports::MembershipPort;
use modules::shared::kernel::{ApplicationError, SplitWeight, MemberRole, Uuid};

pub struct MembershipPortImpl {
    membership_repo: MembershipRepository,
}

#[async_trait]
impl MembershipPort for MembershipPortImpl {
    async fn get_member_weight(
        &self,
        household_id: Uuid,
        user_id: Uuid,
    ) -> Result<SplitWeight, ApplicationError> {
        let membership = self.membership_repo
            .find_by_household_and_user(household_id, user_id)
            .await?
            .ok_or(ApplicationError::MemberNotFound)?;
        Ok(membership.weight)
    }

    async fn list_members(&self, household_id: Uuid) -> Result<Vec<MemberInfo>, ApplicationError> {
        let memberships = self.membership_repo.list_by_household(household_id).await?;
        Ok(memberships.into_iter().map(|m| MemberInfo {
            user_id: m.user_id,
            name: m.user_name,
            weight: m.weight,
            role: m.role,
        }).collect())
    }

    async fn is_admin(&self, household_id: Uuid, user_id: Uuid) -> Result<bool, ApplicationError> {
        let membership = self.membership_repo
            .find_by_household_and_user(household_id, user_id)
            .await?;
        Ok(membership.map(|m| m.role == MemberRole::Admin).unwrap_or(false))
    }
}
```

---

## Composition Root (DI Container)

```rust
// di/container.rs
pub struct Container {
    // Identity
    pub authenticate_use_case: AuthenticateUseCase,
    pub register_user_use_case: RegisterUserUseCase,
    pub validate_token_use_case: ValidateTokenUseCase,

    // Authorization
    pub check_permission_use_case: CheckPermissionUseCase,
    pub grant_permission_use_case: GrantPermissionUseCase,

    // Household
    pub create_household_use_case: CreateHouseholdUseCase,
    pub invite_member_use_case: InviteMemberUseCase,
    pub update_member_weight_use_case: UpdateMemberWeightUseCase,
    pub membership_port: MembershipPortImpl,  // Implementação concreta

    // Billing
    pub create_bill_use_case: CreateBillUseCase,
    pub confirm_bill_use_case: ConfirmBillUseCase,
    pub get_monthly_balances_use_case: GetMonthlyBalancesUseCase,

    // IoT
    pub register_device_use_case: RegisterDeviceUseCase,
    pub ingest_readings_use_case: IngestReadingsUseCase,
    pub get_usage_by_user_use_case: GetUsageByUserUseCase,

    // Shared
    pub event_publisher: KafkaEventPublisher,
    pub unit_of_work: PostgresUnitOfWork,
}

impl Container {
    pub fn build(config: &Config) -> Self {
        // Connections
        let pg_pool = PgPool::connect(&config.database_url_primary).await.unwrap();
        let ts_pool = PgPool::connect(&config.database_url_telemetry).await.unwrap();
        let redis = redis::Client::open(config.redis_url).unwrap();

        // Repositories (Primary DB)
        let user_repo = PostgresUserRepository::new(pg_pool.clone());
        let household_repo = PostgresHouseholdRepository::new(pg_pool.clone());
        let membership_repo = PostgresMembershipRepository::new(pg_pool.clone());
        let bill_type_repo = PostgresBillTypeRepository::new(pg_pool.clone());
        let bill_repo = PostgresBillRepository::new(pg_pool.clone());
        let bill_item_repo = PostgresBillItemRepository::new(pg_pool.clone());
        let bill_split_repo = PostgresBillSplitRepository::new(pg_pool.clone());

        // Repositories (TimescaleDB)
        let device_repo = TimescaleDeviceRepository::new(ts_pool.clone());
        let reading_repo = TimescaleReadingRepository::new(ts_pool.clone());
        let aggregate_repo = TimescaleAggregateRepository::new(ts_pool);

        // Redis services
        let cache = RedisCache::new(redis.clone());
        let token_store = RedisTokenStore::new(redis.clone());
        let rate_limiter = RedisRateLimiter::new(redis.clone());
        let ocr_queue = RedisQueue::new(redis.clone(), "ocr");
        let telemetry_queue = RedisQueue::new(redis, "telemetry");

        // Auth
        let jwt_service = JwtService::new(config.jwt_secret.clone());
        let password_hasher = Argon2Hasher::new();

        // Event Publisher
        let event_publisher = KafkaEventPublisher::new(config.kafka_brokers.clone());

        // Unit of Work
        let uow = PostgresUnitOfWork::new(pg_pool);

        // Identity
        let authenticate_use_case = AuthenticateUseCase::new(
            user_repo.clone(),
            password_hasher.clone(),
            jwt_service.clone(),
            token_store.clone(),
        );

        // Household
        let membership_port = MembershipPortImpl::new(membership_repo.clone());
        let create_household_use_case = CreateHouseholdUseCase::new(
            uow.clone(),
            household_repo,
            membership_port.clone(),
            event_publisher.clone(),
        );

        // Billing
        let create_bill_use_case = CreateBillUseCase::new(
            uow.clone(),
            bill_repo,
            bill_type_repo,
            bill_item_repo,
            bill_split_repo,
            membership_port.clone(),  // ← Injetado aqui
            event_publisher.clone(),
            Some(Box::new(TesseractOcr::new())),
        );

        // ... outros use cases

        Container {
            authenticate_use_case,
            create_household_use_case,
            create_bill_use_case,
            membership_port,
            // ...
        }
    }
}
```

---

## HTTP Routes (Wiring)

```rust
// interface/http/routes.rs
pub fn create_router(container: Container) -> Router {
    Router::new()
        // Identity
        .nest("/auth", identity_routes(container.authenticate_use_case, container.register_user_use_case))
        
        // Household
        .nest("/household", household_routes(
            container.create_household_use_case,
            container.invite_member_use_case,
            container.update_member_weight_use_case,
        ))
        
        // Billing
        .nest("/bills", bill_routes(
            container.create_bill_use_case,
            container.confirm_bill_use_case,
            container.get_monthly_balances_use_case,
        ))
        
        // IoT
        .nest("/iot", iot_routes(
            container.register_device_use_case,
            container.ingest_readings_use_case,
        ))
        .layer(axum::middleware::from_fn(auth_middleware))
        .layer(axum::middleware::from_fn(rate_limit_middleware))
}
```

---

## Testes por Módulo

| Módulo | Unit Tests | Integration Tests |
|--------|------------|-------------------|
| **identity** | Password hashing, JWT generation, token validation | Login flow, refresh token, password change |
| **authorization** | Policy evaluation, permission combinations | Middleware integration, role-based access |
| **household** | Invitation flow, weight calculation, role changes | Member CRUD, invitation acceptance |
| **billing** | Bill aggregate invariants, split calculator, OCR parsing | Create bill → confirm → settle, monthly balances |
| **iot** | Device session management, reading validation | Batch ingest, aggregate queries, MQTT subscription |

---

## Migração Gradual (se necessário)

Se no futuro precisar extrair um módulo para microserviço:

1. **Mantenha o port** igual
2. **Substitua a implementação** por HTTP/gRPC client
3. **Eventos** via message broker (Kafka/RabbitMQ)
4. **Zero breaking changes** no módulo consumidor

```rust
// Futuro: Billing chama Household via HTTP
pub struct HttpMembershipPort {
    client: reqwest::Client,
    base_url: String,
}

#[async_trait]
impl MembershipPort for HttpMembershipPort {
    async fn list_members(&self, household_id: Uuid) -> Result<Vec<MemberInfo>, ApplicationError> {
        self.client.get(format!("{}/households/{}/members", self.base_url, household_id))
            .send().await?
            .json().await?
    }
}
```

---

## Checklist de Conformidade Modular

- [ ] Cada módulo tem `domain/`, `application/`, `infrastructure/`
- [ ] Domain **não** importa de outros módulos
- [ ] Application importa apenas `shared/kernel` + ports de outros módulos
- [ ] Infrastructure implementa ports do próprio módulo + ports de outros módulos
- [ ] Comunicação síncrona via **Ports (traits)**
- [ ] Comunicação assíncrona via **Domain Events**
- [ ] Shared kernel contém apenas: Value Objects puros, Events base, CQRS base, Errors base, Ports transversais
- [ ] Composition root em `di/container.rs` injeta tudo
- [ ] Testes de módulo isolados (mock ports externos)