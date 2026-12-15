# Dividex — Entity Models

This document defines the canonical entity models for both databases. Used as reference for:
- Rust SQLx models (`apps/api/src/models/`)
- Shared Zod/TypeScript types (`packages/shared/src/types/`)
- Database migrations

---

## Primary Database (PostgreSQL — `dividex`)

### Enums

```rust
// BillTypeCategory
enum BillTypeCategory {
    Mercado,
    Energia,
    Iptu,
    Internet,
    Agua,
}

// BillStatus
enum BillStatus {
    Draft,      // Rascunho, editável
    Confirmed,  // Confirmado, aguardando acerto
    Settled,    // Quitado/acertado entre moradores
}

// UserRole
enum UserRole {
    Admin,
    Member,
}
```

---

### 1. Household

```sql
-- households
CREATE TABLE households (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL,
    settings JSONB NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

```rust
// apps/api/src/models/household.rs
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct Household {
    pub id: Uuid,
    pub name: String,
    pub settings: serde_json::Value, // JSONB
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct CreateHouseholdDto {
    #[validate(length(min = 1, max = 100))]
    pub name: String,
    pub settings: Option<serde_json::Value>,
}

#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct UpdateHouseholdDto {
    #[validate(length(min = 1, max = 100))]
    pub name: Option<String>,
    pub settings: Option<serde_json::Value>,
}
```

```typescript
// packages/shared/src/types/household.ts
export interface Household {
  id: string;
  name: string;
  settings: Record<string, unknown>;
  createdAt: string; // ISO 8601
}

export const CreateHouseholdSchema = z.object({
  name: z.string().min(1).max(100),
  settings: z.record(z.unknown()).optional(),
});
export type CreateHouseholdDto = z.infer<typeof CreateHouseholdSchema>;

export const UpdateHouseholdSchema = z.object({
  name: z.string().min(1).max(100).optional(),
  settings: z.record(z.unknown()).optional(),
});
export type UpdateHouseholdDto = z.infer<typeof UpdateHouseholdSchema>;
```

**Settings JSONB structure** (extensível):
```json
{
  "currency": "BRL",
  "locale": "pt-BR",
  "defaultSplitMethod": "weighted",
  "notifications": {
    "newBill": true,
    "billDue": true,
    "settlementReady": true
  },
  "iot": {
    "enabled": false,
    "mqttTopicPrefix": "dividex"
  }
}
```

---

### 2. User

```sql
-- users
CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('admin', 'member')),
    weight_default NUMERIC(5,2) NOT NULL DEFAULT 1.00,
    avatar_url TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_users_household ON users(household_id);
CREATE INDEX idx_users_email ON users(email);
```

```rust
// apps/api/src/models/user.rs
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct User {
    pub id: Uuid,
    pub household_id: Uuid,
    pub name: String,
    pub email: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub role: UserRole,
    pub weight_default: rust_decimal::Decimal, // NUMERIC(5,2)
    pub avatar_url: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct CreateUserDto {
    #[validate(length(min = 1, max = 100))]
    pub name: String,
    #[validate(email)]
    pub email: String,
    #[validate(length(min = 8))]
    pub password: String, // plain, hashed server-side
    pub role: UserRole,
    #[validate(range(min = 0.01, max = 999.99))]
    pub weight_default: Option<rust_decimal::Decimal>,
}

#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct UpdateUserDto {
    #[validate(length(min = 1, max = 100))]
    pub name: Option<String>,
    pub role: Option<UserRole>,
    #[validate(range(min = 0.01, max = 999.99))]
    pub weight_default: Option<rust_decimal::Decimal>,
    pub avatar_url: Option<String>,
}

// Public user (no password_hash)
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PublicUser {
    pub id: Uuid,
    pub household_id: Uuid,
    pub name: String,
    pub email: String,
    pub role: UserRole,
    pub weight_default: rust_decimal::Decimal,
    pub avatar_url: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl From<User> for PublicUser {
    fn from(u: User) -> Self {
        Self {
            id: u.id,
            household_id: u.household_id,
            name: u.name,
            email: u.email,
            role: u.role,
            weight_default: u.weight_default,
            avatar_url: u.avatar_url,
            created_at: u.created_at,
        }
    }
}
```

```typescript
// packages/shared/src/types/user.ts
export enum UserRole {
  Admin = 'admin',
  Member = 'member',
}

export interface User {
  id: string;
  householdId: string;
  name: string;
  email: string;
  role: UserRole;
  weightDefault: number; // 2 decimal places
  avatarUrl?: string;
  createdAt: string;
}

export const CreateUserSchema = z.object({
  name: z.string().min(1).max(100),
  email: z.string().email(),
  password: z.string().min(8),
  role: z.nativeEnum(UserRole),
  weightDefault: z.number().min(0.01).max(999.99).optional(),
});
export type CreateUserDto = z.infer<typeof CreateUserSchema>;

export const UpdateUserSchema = z.object({
  name: z.string().min(1).max(100).optional(),
  role: z.nativeEnum(UserRole).optional(),
  weightDefault: z.number().min(0.01).max(999.99).optional(),
  avatarUrl: z.string().url().optional().nullable(),
});
export type UpdateUserDto = z.infer<typeof UpdateUserSchema>;
```

---

### 3. BillType

```sql
-- bill_types
CREATE TABLE bill_types (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('MERCADO', 'ENERGIA', 'IPTU', 'INTERNET', 'AGUA')),
    config JSONB NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_bill_types_household ON bill_types(household_id);
```

```rust
// apps/api/src/models/bill_type.rs
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct BillType {
    pub id: Uuid,
    pub household_id: Uuid,
    pub name: String,
    pub category: BillTypeCategory,
    pub config: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct CreateBillTypeDto {
    #[validate(length(min = 1, max = 100))]
    pub name: String,
    pub category: BillTypeCategory,
    pub config: Option<serde_json::Value>,
}

#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct UpdateBillTypeDto {
    #[validate(length(min = 1, max = 100))]
    pub name: Option<String>,
    pub category: Option<BillTypeCategory>,
    pub config: Option<serde_json::Value>,
}
```

```typescript
// packages/shared/src/types/billType.ts
export enum BillTypeCategory {
  Mercado = 'MERCADO',
  Energia = 'ENERGIA',
  Iptu = 'IPTU',
  Internet = 'INTERNET',
  Agua = 'AGUA',
}

export interface BillType {
  id: string;
  householdId: string;
  name: string;
  category: BillTypeCategory;
  config: Record<string, unknown>;
  createdAt: string;
}

export const CreateBillTypeSchema = z.object({
  name: z.string().min(1).max(100),
  category: z.nativeEnum(BillTypeCategory),
  config: z.record(z.unknown()).optional(),
});
export type CreateBillTypeDto = z.infer<typeof CreateBillTypeSchema>;

export const UpdateBillTypeSchema = z.object({
  name: z.string().min(1).max(100).optional(),
  category: z.nativeEnum(BillTypeCategory).optional(),
  config: z.record(z.unknown()).optional(),
});
export type UpdateBillTypeDto = z.infer<typeof UpdateBillTypeSchema>;
```

**Config JSONB por categoria** (exemplos):
```json
// MERCADO
{ "includesGas": true, "defaultTags": ["supermercado", "feira", "gas"] }

// ENERGIA
{ "concessionaria": "CPFL", "contaContrato": "123456", "tarifaSocial": false }

// IPTU
{ "ano": 2026, "inscricaoImobiliaria": "123.456.789.00", "parcelas": 10 }

// INTERNET
{ "provedor": "Claro", "plano": "500MB", "vencimentoFixo": 15 }

// AGUA
{ "concessionaria": "Sabesp", "matricula": "987654", "categoria": "residencial" }
```

---

### 4. Bill

```sql
-- bills
CREATE TABLE bills (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    bill_type_id UUID NOT NULL REFERENCES bill_types(id),
    period_start DATE NOT NULL,
    period_end DATE NOT NULL,
    total_amount NUMERIC(12,2) NOT NULL CHECK (total_amount >= 0),
    status TEXT NOT NULL CHECK (status IN ('draft', 'confirmed', 'settled')),
    notes TEXT,
    created_by UUID NOT NULL REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    confirmed_at TIMESTAMPTZ,
    settled_at TIMESTAMPTZ
);

CREATE INDEX idx_bills_household ON bills(household_id);
CREATE INDEX idx_bills_type ON bills(bill_type_id);
CREATE INDEX idx_bills_period ON bills(period_start, period_end);
CREATE INDEX idx_bills_status ON bills(status);
```

```rust
// apps/api/src/models/bill.rs
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct Bill {
    pub id: Uuid,
    pub household_id: Uuid,
    pub bill_type_id: Uuid,
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub total_amount: rust_decimal::Decimal,
    pub status: BillStatus,
    pub notes: Option<String>,
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
    pub confirmed_at: Option<DateTime<Utc>>,
    pub settled_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct CreateBillDto {
    pub bill_type_id: Uuid,
    #[validate(custom = "validate_period")]
    pub period_start: NaiveDate,
    #[validate(custom = "validate_period")]
    pub period_end: NaiveDate,
    #[validate(range(min = 0.01))]
    pub total_amount: rust_decimal::Decimal,
    pub notes: Option<String>,
    pub items: Vec<CreateBillItemDto>,
    pub splits: Vec<CreateBillSplitDto>, // weights per user
}

#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct UpdateBillDto {
    pub period_start: Option<NaiveDate>,
    pub period_end: Option<NaiveDate>,
    #[validate(range(min = 0.01))]
    pub total_amount: Option<rust_decimal::Decimal>,
    pub status: Option<BillStatus>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BillWithRelations {
    #[serde(flatten)]
    pub bill: Bill,
    pub bill_type: BillType,
    pub items: Vec<BillItem>,
    pub splits: Vec<BillSplit>,
    pub created_by_user: PublicUser,
}
```

```typescript
// packages/shared/src/types/bill.ts
export enum BillStatus {
  Draft = 'draft',
  Confirmed = 'confirmed',
  Settled = 'settled',
}

export interface Bill {
  id: string;
  householdId: string;
  billTypeId: string;
  periodStart: string; // YYYY-MM-DD
  periodEnd: string;
  totalAmount: number;
  status: BillStatus;
  notes?: string;
  createdBy: string;
  createdAt: string;
  confirmedAt?: string;
  settledAt?: string;
}

export interface BillWithRelations extends Bill {
  billType: BillType;
  items: BillItem[];
  splits: BillSplit[];
  createdByUser: PublicUser;
}

export const CreateBillSchema = z.object({
  billTypeId: z.string().uuid(),
  periodStart: z.string().regex(/^\d{4}-\d{2}-\d{2}$/),
  periodEnd: z.string().regex(/^\d{4}-\d{2}-\d{2}$/),
  totalAmount: z.number().positive().multipleOf(0.01),
  notes: z.string().optional(),
  items: z.array(CreateBillItemSchema),
  splits: z.array(CreateBillSplitSchema),
}).refine((data) => data.periodStart <= data.periodEnd, {
  message: 'periodStart deve ser <= periodEnd',
  path: ['periodStart'],
});
export type CreateBillDto = z.infer<typeof CreateBillSchema>;

export const UpdateBillSchema = z.object({
  periodStart: z.string().regex(/^\d{4}-\d{2}-\d{2}$/).optional(),
  periodEnd: z.string().regex(/^\d{4}-\d{2}-\d{2}$/).optional(),
  totalAmount: z.number().positive().multipleOf(0.01).optional(),
  status: z.nativeEnum(BillStatus).optional(),
  notes: z.string().optional(),
});
export type UpdateBillDto = z.infer<typeof UpdateBillSchema>;
```

---

### 5. BillItem (NF-e line items)

```sql
-- bill_items
CREATE TABLE bill_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bill_id UUID NOT NULL REFERENCES bills(id) ON DELETE CASCADE,
    description TEXT NOT NULL,
    quantity NUMERIC(10,3) NOT NULL CHECK (quantity > 0),
    unit_price NUMERIC(12,2) NOT NULL CHECK (unit_price >= 0),
    total_price NUMERIC(12,2) NOT NULL CHECK (total_price >= 0),
    category TEXT, -- free-text tag: "hortifruti", "limpeza", "gas", etc.
    metadata JSONB NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_bill_items_bill ON bill_items(bill_id);
```

```rust
// apps/api/src/models/bill_item.rs
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct BillItem {
    pub id: Uuid,
    pub bill_id: Uuid,
    pub description: String,
    pub quantity: rust_decimal::Decimal, // NUMERIC(10,3)
    pub unit_price: rust_decimal::Decimal,
    pub total_price: rust_decimal::Decimal,
    pub category: Option<String>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct CreateBillItemDto {
    #[validate(length(min = 1, max = 500))]
    pub description: String,
    #[validate(range(min = 0.001))]
    pub quantity: rust_decimal::Decimal,
    #[validate(range(min = 0))]
    pub unit_price: rust_decimal::Decimal,
    #[validate(range(min = 0))]
    pub total_price: rust_decimal::Decimal,
    pub category: Option<String>,
    pub metadata: Option<serde_json::Value>,
}
```

```typescript
// packages/shared/src/types/billItem.ts
export interface BillItem {
  id: string;
  billId: string;
  description: string;
  quantity: number; // 3 decimal places
  unitPrice: number;
  totalPrice: number;
  category?: string;
  metadata: Record<string, unknown>;
  createdAt: string;
}

export const CreateBillItemSchema = z.object({
  description: z.string().min(1).max(500),
  quantity: z.number().positive().multipleOf(0.001),
  unitPrice: z.number().min(0).multipleOf(0.01),
  totalPrice: z.number().min(0).multipleOf(0.01),
  category: z.string().max(100).optional(),
  metadata: z.record(z.unknown()).optional(),
});
export type CreateBillItemDto = z.infer<typeof CreateBillItemSchema>;
```

**Metadata OCR** (quando importado de NF-e):
```json
{
  "nfeNumber": "12345678901234567890123456789012345678901234",
  "nfeSeries": "1",
  "nfeItemIndex": 3,
  "gtin": "7891234567890",
  "ncm": "22030000",
  "cfop": "5102",
  "unit": "UN",
  "ocrConfidence": 0.94,
  "originalText": "CERVEJA SKOL LATA 350ML     6     4,50    27,00"
}
```

---

### 6. BillSplit (Weight matrix per bill)

```sql
-- bill_splits
CREATE TABLE bill_splits (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bill_id UUID NOT NULL REFERENCES bills(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    weight NUMERIC(5,2) NOT NULL CHECK (weight >= 0),
    amount_calculated NUMERIC(12,2) NOT NULL CHECK (amount_calculated >= 0),
    is_custom BOOLEAN NOT NULL DEFAULT false,
    UNIQUE (bill_id, user_id)
);

CREATE INDEX idx_bill_splits_bill ON bill_splits(bill_id);
```

```rust
// apps/api/src/models/bill_split.rs
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct BillSplit {
    pub id: Uuid,
    pub bill_id: Uuid,
    pub user_id: Uuid,
    pub weight: rust_decimal::Decimal, // NUMERIC(5,2) - percentage * 100
    pub amount_calculated: rust_decimal::Decimal,
    pub is_custom: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct CreateBillSplitDto {
    pub user_id: Uuid,
    #[validate(range(min = 0, max = 10000))] // 0-100% * 100
    pub weight: rust_decimal::Decimal,
    // amount_calculated computed server-side
    pub is_custom: Option<bool>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BillSplitWithUser {
    #[serde(flatten)]
    pub split: BillSplit,
    pub user: PublicUser,
}
```

```typescript
// packages/shared/src/types/billSplit.ts
export interface BillSplit {
  id: string;
  billId: string;
  userId: string;
  weight: number; // percentage * 100 (e.g., 5000 = 50.00%)
  amountCalculated: number;
  isCustom: boolean;
  createdAt: string;
}

export interface BillSplitWithUser extends BillSplit {
  user: PublicUser;
}

export const CreateBillSplitSchema = z.object({
  userId: z.string().uuid(),
  weight: z.number().min(0).max(10000).multipleOf(0.01),
  isCustom: z.boolean().optional(),
});
export type CreateBillSplitDto = z.infer<typeof CreateBillSplitSchema>;
```

**Regra de validação**: `SUM(weight) = 10000` (100%) para cada `bill_id`. Validado no backend ao criar/atualizar splits.

---

### 7. Summary Views (Computed)

```sql
-- View: monthly balances per user (who owes whom)
CREATE VIEW v_monthly_balances AS
SELECT
    b.household_id,
    date_trunc('month', b.period_start)::date AS month,
    bs.user_id,
    u.name AS user_name,
    SUM(bs.amount_calculated) AS total_owed,
    SUM(CASE WHEN b.created_by = bs.user_id THEN b.total_amount ELSE 0 END) AS total_paid,
    SUM(CASE WHEN b.created_by = bs.user_id THEN b.total_amount ELSE 0 END) - SUM(bs.amount_calculated) AS net_balance
FROM bills b
JOIN bill_splits bs ON bs.bill_id = b.id
JOIN users u ON u.id = bs.user_id
WHERE b.status IN ('confirmed', 'settled')
GROUP BY b.household_id, month, bs.user_id, u.name;

-- View: spending by category
CREATE VIEW v_spending_by_category AS
SELECT
    b.household_id,
    bt.category AS bill_category,
    bi.category AS item_category,
    date_trunc('month', b.period_start)::date AS month,
    SUM(bi.total_price) AS total
FROM bills b
JOIN bill_types bt ON bt.id = b.bill_type_id
JOIN bill_items bi ON bi.bill_id = b.id
WHERE b.status IN ('confirmed', 'settled')
GROUP BY b.household_id, bt.category, bi.category, month;
```

---

## Telemetry Database (TimescaleDB — `dividex_telemetry`)

### 1. IoT Device (mirrored from primary for query locality)

```sql
-- iot_devices
CREATE TABLE iot_devices (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL,
    type TEXT NOT NULL CHECK (type IN ('shower', 'area', 'custom')),
    location TEXT NOT NULL,
    user_id UUID, -- assigned person (nullable)
    config JSONB NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_iot_devices_household ON iot_devices(household_id);
CREATE INDEX idx_iot_devices_user ON iot_devices(user_id);
```

```rust
// apps/api/src/models/iot_device.rs
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct IoTDevice {
    pub id: Uuid,
    pub household_id: Uuid,
    pub device_type: IoTDeviceType,
    pub location: String,
    pub user_id: Option<Uuid>,
    pub config: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, sqlx::Type)]
#[sqlx(type_name = "iot_device_type", rename_all = "lowercase")]
pub enum IoTDeviceType {
    Shower,
    Area,
    Custom,
}
```

```typescript
// packages/shared/src/types/iot.ts
export enum IoTDeviceType {
  Shower = 'shower',
  Area = 'area',
  Custom = 'custom',
}

export interface IoTDevice {
  id: string;
  householdId: string;
  type: IoTDeviceType;
  location: string;
  userId?: string;
  config: Record<string, unknown>;
  createdAt: string;
}
```

**Config JSONB por tipo**:
```json
// shower
{ "flowSensorPin": 2, "calibrationFactor": 7.5, "tempSensorPin": 4, "minFlowMlPerSec": 10 }

// area (presence)
{ "sensorType": "pir", "pin": 5, "debounceMs": 1000, "zone": "living_room" }
```

---

### 2. IoT Readings (Hypertable)

```sql
-- iot_readings (hypertable)
CREATE TABLE iot_readings (
    device_id UUID NOT NULL REFERENCES iot_devices(id) ON DELETE CASCADE,
    ts TIMESTAMPTZ NOT NULL,
    flow_ml NUMERIC(10,2),        -- instantaneous flow (ml) or session total
    duration_sec INT,             -- session duration in seconds
    temp_c NUMERIC(5,2),          -- temperature Celsius
    presence BOOLEAN,             -- for area sensors
    session_id UUID,              -- groups readings into a shower session
    metadata JSONB NOT NULL DEFAULT '{}'
);

SELECT create_hypertable('iot_readings', 'ts', chunk_time_interval => INTERVAL '1 day');

-- Compression
ALTER TABLE iot_readings SET (
    timescaledb.compress,
    timescaledb.compress_segmentby = 'device_id'
);
SELECT add_compression_policy('iot_readings', INTERVAL '7 days');

-- Indexes
CREATE INDEX idx_iot_readings_device_ts ON iot_readings(device_id, ts DESC);
CREATE INDEX idx_iot_readings_session ON iot_readings(session_id) WHERE session_id IS NOT NULL;
```

```rust
// apps/api/src/models/iot_reading.rs
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct IoTReading {
    pub device_id: Uuid,
    pub ts: DateTime<Utc>,
    pub flow_ml: Option<rust_decimal::Decimal>,
    pub duration_sec: Option<i32>,
    pub temp_c: Option<rust_decimal::Decimal>,
    pub presence: Option<bool>,
    pub session_id: Option<Uuid>,
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct CreateIoTReadingDto {
    pub device_id: Uuid,
    pub ts: DateTime<Utc>,
    pub flow_ml: Option<rust_decimal::Decimal>,
    pub duration_sec: Option<i32>,
    #[validate(range(min = -50.0, max = 150.0))]
    pub temp_c: Option<rust_decimal::Decimal>,
    pub presence: Option<bool>,
    pub session_id: Option<Uuid>,
    pub metadata: Option<serde_json::Value>,
}

// Batch insert for ESP32 (multiple readings per request)
#[derive(Debug, Clone, serde::Deserialize, validator::Validate)]
pub struct BatchIoTReadingsDto {
    #[validate(length(min = 1, max = 1000))]
    pub readings: Vec<CreateIoTReadingDto>,
}
```

```typescript
// packages/shared/src/types/iot.ts (continued)
export interface IoTReading {
  deviceId: string;
  ts: string;
  flowMl?: number;
  durationSec?: number;
  tempC?: number;
  presence?: boolean;
  sessionId?: string;
  metadata: Record<string, unknown>;
}

export const CreateIoTReadingSchema = z.object({
  deviceId: z.string().uuid(),
  ts: z.string().datetime(),
  flowMl: z.number().min(0).multipleOf(0.01).optional(),
  durationSec: z.number().int().positive().optional(),
  tempC: z.number().min(-50).max(150).multipleOf(0.01).optional(),
  presence: z.boolean().optional(),
  sessionId: z.string().uuid().optional(),
  metadata: z.record(z.unknown()).optional(),
});
export type CreateIoTReadingDto = z.infer<typeof CreateIoTReadingSchema>;

export const BatchIoTReadingsSchema = z.object({
  readings: z.array(CreateIoTReadingSchema).min(1).max(1000),
});
export type BatchIoTReadingsDto = z.infer<typeof BatchIoTReadingsSchema>;
```

---

### 3. Continuous Aggregates (Pre-computed)

```sql
-- Hourly aggregate (continuous materialized view)
CREATE MATERIALIZED VIEW iot_readings_1h
WITH (timescaledb.continuous) AS
SELECT
    device_id,
    time_bucket('1 hour', ts) AS bucket,
    COUNT(*) AS reading_count,
    SUM(flow_ml) AS total_flow_ml,
    AVG(temp_c) AS avg_temp_c,
    MAX(temp_c) AS max_temp_c,
    SUM(CASE WHEN presence THEN 1 ELSE 0 END) AS presence_count,
    COUNT(DISTINCT session_id) FILTER (WHERE session_id IS NOT NULL) AS session_count
FROM iot_readings
GROUP BY device_id, bucket;

SELECT add_continuous_aggregate_policy('iot_readings_1h',
    start_offset => INTERVAL '2 hours',
    end_offset => INTERVAL '1 hour');

-- Daily aggregate
CREATE MATERIALIZED VIEW iot_readings_1d
WITH (timescaledb.continuous) AS
SELECT
    device_id,
    time_bucket('1 day', ts) AS bucket,
    SUM(total_flow_ml) AS total_flow_ml,
    AVG(avg_temp_c) AS avg_temp_c,
    MAX(max_temp_c) AS max_temp_c,
    SUM(presence_count) AS presence_count,
    SUM(session_count) AS session_count
FROM iot_readings_1h
GROUP BY device_id, bucket;

SELECT add_continuous_aggregate_policy('iot_readings_1d',
    start_offset => INTERVAL '2 days',
    end_offset => INTERVAL '1 day');

-- Retention: raw data 2 years, aggregates forever
SELECT add_retention_policy('iot_readings', INTERVAL '2 years');
```

```rust
// apps/api/src/models/iot_aggregates.rs
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct IoTReadingHourly {
    pub device_id: Uuid,
    pub bucket: DateTime<Utc>,
    pub reading_count: i64,
    pub total_flow_ml: Option<rust_decimal::Decimal>,
    pub avg_temp_c: Option<rust_decimal::Decimal>,
    pub max_temp_c: Option<rust_decimal::Decimal>,
    pub presence_count: i64,
    pub session_count: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct IoTReadingDaily {
    pub device_id: Uuid,
    pub bucket: NaiveDate,
    pub total_flow_ml: Option<rust_decimal::Decimal>,
    pub avg_temp_c: Option<rust_decimal::Decimal>,
    pub max_temp_c: Option<rust_decimal::Decimal>,
    pub presence_count: i64,
    pub session_count: i64,
}
```

```typescript
// packages/shared/src/types/iot.ts (continued)
export interface IoTReadingHourly {
  deviceId: string;
  bucket: string; // ISO 8601 hour start
  readingCount: number;
  totalFlowMl?: number;
  avgTempC?: number;
  maxTempC?: number;
  presenceCount: number;
  sessionCount: number;
}

export interface IoTReadingDaily {
  deviceId: string;
  bucket: string; // YYYY-MM-DD
  totalFlowMl?: number;
  avgTempC?: number;
  maxTempC?: number;
  presenceCount: number;
  sessionCount: number;
}
```

---

## Relationships Diagram

```
┌─────────────┐       ┌─────────────┐       ┌─────────────┐
│  Household  │──1:N──│    User     │       │  BillType   │
└─────────────┘       └─────────────┘       └──────┬──────┘
      │                     │                      │
      │                     │                      │
      ▼                     ▼                      ▼
┌─────────────────────────────────────────────────────────┐
│                           Bill                           │
│  (period, total, status, notes, created_by)             │
└─────────────────────────────────────────────────────────┘
      │                              │
      │ 1:N                          │ 1:N
      ▼                              ▼
┌─────────────┐              ┌─────────────┐
│  BillItem   │              │ BillSplit   │
│  (NF-e      │              │ (weight,    │
│   items)    │              │  amount)    │
└─────────────┘              └──────┬──────┘
                                    │
                                    │ N:1
                                    ▼
                              ┌─────────────┐
                              │    User     │ (split owner)
                              └─────────────┘

┌─────────────────────────────────────────────────────────────────┐
│                          TimescaleDB                            │
│  ┌─────────────┐       ┌─────────────────────────────────────┐  │
│  │ IoTDevice   │──1:N──│        iot_readings (hypertable)    │  │
│  │ (mirrored)  │       │  (device_id, ts, flow_ml, temp_c,   │  │
│  └─────────────┘       │   presence, session_id)             │  │
│                        └─────────────────────────────────────┘  │
│                                    │                            │
│                        ┌───────────┴───────────┐                │
│                        ▼                       ▼                │
│               ┌───────────────┐        ┌───────────────┐       │
│               │ iot_readings_1h│        │ iot_readings_1d│       │
│               │ (continuous)   │        │ (continuous)   │       │
│               └───────────────┘        └───────────────┘       │
└─────────────────────────────────────────────────────────────────┘
```

---

## Validation Rules Summary

| Entity | Rule |
|--------|------|
| **Household** | `name` unique per deploy (single household) |
| **User** | `email` unique globally; `weight_default > 0` |
| **BillType** | `category` ∈ {MERCADO, ENERGIA, IPTU, INTERNET, AGUA} |
| **Bill** | `period_start ≤ period_end`; `total_amount > 0`; `status` transitions: draft → confirmed → settled |
| **BillItem** | `quantity > 0`; `unit_price ≥ 0`; `total_price = quantity × unit_price` (validated) |
| **BillSplit** | `weight ≥ 0`; `Σ(weight) = 10000` per bill; `amount_calculated = total_amount × weight / 10000` |
| **IoTDevice** | `type` ∈ {shower, area, custom}; `user_id` nullable |
| **IoTReading** | `ts` not future (> now + 5min); at least one metric present |
| **Continuous Aggregates** | Auto-refreshed by TimescaleDB policies |

---

## Rust Module Structure

```rust
// apps/api/src/models/mod.rs
pub mod household;
pub mod user;
pub mod bill_type;
pub mod bill;
pub mod bill_item;
pub mod bill_split;
pub mod iot_device;
pub mod iot_reading;
pub mod iot_aggregates;

// Re-exports
pub use household::{Household, CreateHouseholdDto, UpdateHouseholdDto};
pub use user::{User, PublicUser, CreateUserDto, UpdateUserDto, UserRole};
pub use bill_type::{BillType, CreateBillTypeDto, UpdateBillTypeDto, BillTypeCategory};
pub use bill::{Bill, BillWithRelations, CreateBillDto, UpdateBillDto, BillStatus};
pub use bill_item::{BillItem, CreateBillItemDto};
pub use bill_split::{BillSplit, BillSplitWithUser, CreateBillSplitDto};
pub use iot_device::{IoTDevice, IoTDeviceType};
pub use iot_reading::{IoTReading, CreateIoTReadingDto, BatchIoTReadingsDto};
pub use iot_aggregates::{IoTReadingHourly, IoTReadingDaily};
```

---

## Shared Package Exports

```typescript
// packages/shared/src/index.ts
export * from './types/household';
export * from './types/user';
export * from './types/billType';
export * from './types/bill';
export * from './types/billItem';
export * from './types/billSplit';
export * from './types/iot';
export * from './schemas/api'; // Request/Response schemas
export * from './constants';   // Enums, default weights, etc.
```

---

## Migration Files (Reference)

| File | Database | Description |
|------|----------|-------------|
| `001_create_households.sql` | Primary | households table |
| `002_create_users.sql` | Primary | users table + indexes |
| `003_create_bill_types.sql` | Primary | bill_types table |
| `004_create_bills.sql` | Primary | bills table + indexes |
| `005_create_bill_items.sql` | Primary | bill_items table |
| `006_create_bill_splits.sql` | Primary | bill_splits table + unique constraint |
| `007_create_views.sql` | Primary | v_monthly_balances, v_spending_by_category |
| `100_init_telemetry.sql` | TimescaleDB | Extension, iot_devices, iot_readings hypertable, compression, continuous aggregates, retention |