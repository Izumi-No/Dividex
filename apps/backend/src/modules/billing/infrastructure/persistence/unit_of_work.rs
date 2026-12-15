use crate::modules::billing::domain::aggregates::{Bill, BillType};
use crate::modules::billing::domain::entities::{BillItem, BillItemSplit, BillSplit};
use crate::modules::billing::domain::repositories::BillRepositoryError;
use crate::modules::billing::domain::value_objects::{
    BillId, BillItemId, BillItemSplitId, BillSplitId, BillTypeId,
};

use crate::modules::household::domain::aggregates::Household;
use crate::modules::household::domain::entities::Member;
use crate::modules::household::domain::repositories::HouseholdRepositoryError;
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId, Weight};
use crate::modules::identity::domain::value_objects::UserId;
use sqlx::{PgPool, Row, Transaction, types::uuid::Uuid};
use std::cell::UnsafeCell;
use time::{Date, OffsetDateTime};

/// Factory for creating UnitOfWork with transaction-bound repositories
pub struct BillingUnitOfWorkFactory {
    pool: PgPool,
}

impl BillingUnitOfWorkFactory {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Create a new UnitOfWork with transaction-bound repositories
    pub async fn begin(&self) -> Result<BillingUnitOfWork, sqlx::Error> {
        let tx = self.pool.begin().await?;
        Ok(BillingUnitOfWork {
            tx: UnsafeCell::new(Some(tx)),
        })
    }
}

/// Unit of Work with transaction-bound operations
/// Uses UnsafeCell for interior mutability since UnitOfWork guarantees single-threaded access
pub struct BillingUnitOfWork {
    tx: UnsafeCell<Option<Transaction<'static, sqlx::Postgres>>>,
}

impl BillingUnitOfWork {
    fn conn(&mut self) -> &mut sqlx::postgres::PgConnection {
        let opt: &mut Option<Transaction<'static, sqlx::Postgres>> = unsafe { &mut *self.tx.get() };
        let tx = opt.as_mut().expect("Transaction already taken");
        &mut *tx
    }

    pub fn transaction(&mut self) -> Option<&mut Transaction<'static, sqlx::Postgres>> {
        let opt: &mut Option<Transaction<'static, sqlx::Postgres>> = unsafe { &mut *self.tx.get() };
        opt.as_mut()
    }

    pub async fn commit(self) -> Result<(), sqlx::Error> {
        let opt: &mut Option<Transaction<'static, sqlx::Postgres>> = unsafe { &mut *self.tx.get() };
        if let Some(tx) = opt.take() {
            tx.commit().await
        } else {
            Ok(())
        }
    }

    pub async fn rollback(self) -> Result<(), sqlx::Error> {
        let opt: &mut Option<Transaction<'static, sqlx::Postgres>> = unsafe { &mut *self.tx.get() };
        if let Some(tx) = opt.take() {
            tx.rollback().await
        } else {
            Ok(())
        }
    }

    // Household operations (transaction-bound)
    pub async fn save_household(
        &mut self,
        household: &Household,
    ) -> Result<(), HouseholdRepositoryError> {
        sqlx::query(
            r#"
            INSERT INTO households (id, name, created_by, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(Uuid::from(household.id()))
        .bind(household.name())
        .bind(Uuid::from(household.created_by()))
        .bind(household.created_at())
        .bind(household.updated_at())
        .execute(self.conn())
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        for member in household.members().values() {
            self.save_member(member).await?;
        }

        Ok(())
    }

    pub async fn find_household_by_id(
        &mut self,
        id: &HouseholdId,
    ) -> Result<Option<Household>, HouseholdRepositoryError> {
        let row = sqlx::query(
            r#"
            SELECT id, name, created_by, created_at, updated_at
            FROM households
            WHERE id = $1
            "#,
        )
        .bind(Uuid::from(*id))
        .fetch_optional(self.conn())
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        let row = match row {
            Some(row) => row,
            None => return Ok(None),
        };

        let household_id = HouseholdId::from(
            row.try_get::<Uuid, _>("id")
                .map_err(HouseholdRepositoryError::Database)?,
        );
        let name: String = row
            .try_get("name")
            .map_err(HouseholdRepositoryError::Database)?;
        let created_by = UserId::from(
            row.try_get::<Uuid, _>("created_by")
                .map_err(HouseholdRepositoryError::Database)?,
        );
        let created_at: OffsetDateTime = row
            .try_get("created_at")
            .map_err(HouseholdRepositoryError::Database)?;
        let updated_at: OffsetDateTime = row
            .try_get("updated_at")
            .map_err(HouseholdRepositoryError::Database)?;

        let members = self.find_members_by_household(&household_id).await?;

        Ok(Some(Household::reconstruct(
            household_id,
            name,
            created_by,
            members,
            created_at,
            updated_at,
        )))
    }

    pub async fn find_household_by_user_id(
        &mut self,
        user_id: &UserId,
    ) -> Result<Option<Household>, HouseholdRepositoryError> {
        let row = sqlx::query(
            r#"
            SELECT h.id
            FROM households h
            JOIN members m ON h.id = m.household_id
            WHERE m.user_id = $1 AND m.left_at IS NULL
            "#,
        )
        .bind(Uuid::from(*user_id))
        .fetch_optional(self.conn())
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        match row {
            Some(row) => {
                let household_id = HouseholdId::from(
                    row.try_get::<Uuid, _>("id")
                        .map_err(HouseholdRepositoryError::Database)?,
                );
                self.find_household_by_id(&household_id).await
            }
            None => Ok(None),
        }
    }

    pub async fn find_all_households(
        &mut self,
    ) -> Result<Vec<Household>, HouseholdRepositoryError> {
        // Single JOIN query: avoids the N+1 caused by loading members per
        // household in a separate round trip.
        let rows = sqlx::query(
            r#"
            SELECT
                h.id AS household_id,
                h.name AS household_name,
                h.created_by,
                h.created_at,
                h.updated_at,
                m.id AS member_id,
                m.household_id AS member_household_id,
                m.user_id,
                m.name AS member_name,
                m.weight_bps,
                m.is_admin,
                m.joined_at,
                m.left_at
            FROM households h
            LEFT JOIN members m ON h.id = m.household_id
            ORDER BY h.created_at DESC, m.joined_at
            "#,
        )
        .fetch_all(self.conn())
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        let mut grouped: Vec<(
            HouseholdId,
            String,
            UserId,
            OffsetDateTime,
            OffsetDateTime,
            Vec<Member>,
        )> = Vec::with_capacity(rows.len());
        let mut index_by_id: std::collections::HashMap<HouseholdId, usize> =
            std::collections::HashMap::new();

        for row in rows {
            let household_id = HouseholdId::from(
                row.try_get::<Uuid, _>("household_id")
                    .map_err(HouseholdRepositoryError::Database)?,
            );
            let name: String = row
                .try_get("household_name")
                .map_err(HouseholdRepositoryError::Database)?;
            let created_by = UserId::from(
                row.try_get::<Uuid, _>("created_by")
                    .map_err(HouseholdRepositoryError::Database)?,
            );
            let created_at: OffsetDateTime = row
                .try_get("created_at")
                .map_err(HouseholdRepositoryError::Database)?;
            let updated_at: OffsetDateTime = row
                .try_get("updated_at")
                .map_err(HouseholdRepositoryError::Database)?;

            let slot = *index_by_id.entry(household_id).or_insert_with(|| {
                grouped.push((
                    household_id,
                    name.clone(),
                    created_by,
                    created_at,
                    updated_at,
                    Vec::new(),
                ));
                grouped.len() - 1
            });

            // LEFT JOIN yields NULL member columns for households with no members.
            let member_id: Option<Uuid> = row.try_get("member_id").ok();
            if member_id.is_some() {
                let member = Self::row_to_joined_member(&row)?;
                grouped[slot].5.push(member);
            }
        }

        Ok(grouped
            .into_iter()
            .map(|(id, name, created_by, created_at, updated_at, members)| {
                Household::reconstruct(id, name, created_by, members, created_at, updated_at)
            })
            .collect())
    }

    // Member operations (transaction-bound)
    pub async fn save_member(&mut self, member: &Member) -> Result<(), HouseholdRepositoryError> {
        sqlx::query(
            r#"
            INSERT INTO members (id, household_id, user_id, name, weight_bps, is_admin, joined_at, left_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                weight_bps = EXCLUDED.weight_bps,
                is_admin = EXCLUDED.is_admin,
                left_at = EXCLUDED.left_at
            "#,
        )
        .bind(Uuid::from(member.id()))
        .bind(member.household_id())
        .bind(Uuid::from(member.user_id()))
        .bind(member.name())
        .bind(member.weight_default().basis_points() as i32)
        .bind(member.is_admin())
        .bind(member.joined_at())
        .bind(member.left_at())
        .execute(self.conn())
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        Ok(())
    }

    pub async fn find_member_by_id(
        &mut self,
        id: &MemberId,
    ) -> Result<Option<Member>, HouseholdRepositoryError> {
        let row = sqlx::query(
            r#"
            SELECT id, household_id, user_id, name, weight_bps, is_admin, joined_at, left_at
            FROM members
            WHERE id = $1
            "#,
        )
        .bind(Uuid::from(*id))
        .fetch_optional(self.conn())
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        row.map(|row| Self::row_to_member(&row)).transpose()
    }

    pub async fn find_members_by_household(
        &mut self,
        household_id: &HouseholdId,
    ) -> Result<Vec<Member>, HouseholdRepositoryError> {
        let rows = sqlx::query(
            r#"
            SELECT id, household_id, user_id, name, weight_bps, is_admin, joined_at, left_at
            FROM members
            WHERE household_id = $1
            ORDER BY joined_at
            "#,
        )
        .bind(Uuid::from(*household_id))
        .fetch_all(self.conn())
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        rows.iter().map(Self::row_to_member).collect()
    }

    pub async fn find_member_by_user_id(
        &mut self,
        user_id: &UserId,
    ) -> Result<Option<Member>, HouseholdRepositoryError> {
        let row = sqlx::query(
            r#"
            SELECT id, household_id, user_id, name, weight_bps, is_admin, joined_at, left_at
            FROM members
            WHERE user_id = $1 AND left_at IS NULL
            "#,
        )
        .bind(Uuid::from(*user_id))
        .fetch_optional(self.conn())
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        row.map(|row| Self::row_to_member(&row)).transpose()
    }

    fn row_to_member(row: &sqlx::postgres::PgRow) -> Result<Member, HouseholdRepositoryError> {
        let id: Uuid = row
            .try_get("id")
            .map_err(HouseholdRepositoryError::Database)?;
        let household_id: Uuid = row
            .try_get("household_id")
            .map_err(HouseholdRepositoryError::Database)?;
        let user_id: Uuid = row
            .try_get("user_id")
            .map_err(HouseholdRepositoryError::Database)?;
        let name: String = row
            .try_get("name")
            .map_err(HouseholdRepositoryError::Database)?;
        let weight_bps: i32 = row
            .try_get("weight_bps")
            .map_err(HouseholdRepositoryError::Database)?;
        let is_admin: bool = row
            .try_get("is_admin")
            .map_err(HouseholdRepositoryError::Database)?;
        let joined_at: OffsetDateTime = row
            .try_get("joined_at")
            .map_err(HouseholdRepositoryError::Database)?;
        let left_at: Option<OffsetDateTime> = row
            .try_get("left_at")
            .map_err(HouseholdRepositoryError::Database)?;

        let weight = Weight::from_basis_points(weight_bps as u32).map_err(|_| {
            HouseholdRepositoryError::Database(sqlx::Error::Decode("invalid weight".into()))
        })?;

        Ok(Member::reconstruct(
            MemberId::from(id),
            household_id,
            UserId::from(user_id),
            name,
            weight,
            is_admin,
            joined_at,
            left_at,
        ))
    }

    /// Converts a row produced by the household+member JOIN query.
    ///
    /// The JOIN aliases member columns (`member_id`, `member_household_id`,
    /// `member_name`) to avoid colliding with the household columns.
    fn row_to_joined_member(
        row: &sqlx::postgres::PgRow,
    ) -> Result<Member, HouseholdRepositoryError> {
        let id: Uuid = row
            .try_get("member_id")
            .map_err(HouseholdRepositoryError::Database)?;
        let household_id: Uuid = row
            .try_get("member_household_id")
            .map_err(HouseholdRepositoryError::Database)?;
        let user_id: Uuid = row
            .try_get("user_id")
            .map_err(HouseholdRepositoryError::Database)?;
        let name: String = row
            .try_get("member_name")
            .map_err(HouseholdRepositoryError::Database)?;
        let weight_bps: i32 = row
            .try_get("weight_bps")
            .map_err(HouseholdRepositoryError::Database)?;
        let is_admin: bool = row
            .try_get("is_admin")
            .map_err(HouseholdRepositoryError::Database)?;
        let joined_at: OffsetDateTime = row
            .try_get("joined_at")
            .map_err(HouseholdRepositoryError::Database)?;
        let left_at: Option<OffsetDateTime> = row
            .try_get("left_at")
            .map_err(HouseholdRepositoryError::Database)?;

        let weight = Weight::from_basis_points(weight_bps as u32).map_err(|_| {
            HouseholdRepositoryError::Database(sqlx::Error::Decode("invalid weight".into()))
        })?;

        Ok(Member::reconstruct(
            MemberId::from(id),
            household_id,
            UserId::from(user_id),
            name,
            weight,
            is_admin,
            joined_at,
            left_at,
        ))
    }

    // Bill operations
    pub async fn save_bill(&mut self, bill: &Bill) -> Result<(), BillRepositoryError> {
        let blame_json = serde_json::to_value(bill.blame())
            .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        sqlx::query(
            r#"
            INSERT INTO bills (id, household_id, bill_type_id.map(BillTypeId::from), name, category, period_start, period_end,
                               total_amount_cents, status, split_method, notes, created_by,
                               created_at, confirmed_at, settled_at, blame_json)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                category = EXCLUDED.category,
                period_start = EXCLUDED.period_start,
                period_end = EXCLUDED.period_end,
                total_amount_cents = EXCLUDED.total_amount_cents,
                status = EXCLUDED.status,
                split_method = EXCLUDED.split_method,
                notes = EXCLUDED.notes,
                confirmed_at = EXCLUDED.confirmed_at,
                settled_at = EXCLUDED.settled_at,
                blame_json = EXCLUDED.blame_json
            "#,
        )
        .bind(bill.id())
        .bind(bill.household_id())
        .bind(bill.bill_type_id())
        .bind(bill.name())
        .bind(bill.category().to_string())
        .bind(bill.period().start())
        .bind(bill.period().end())
        .bind(bill.total_amount().cents())
        .bind(bill.status().to_string())
        .bind(bill.split_method().to_string())
        .bind(bill.notes())
        .bind(Uuid::from(bill.created_by()))
        .bind(bill.created_at())
        .bind(bill.confirmed_at())
        .bind(bill.settled_at())
        .bind(blame_json)
        .execute(self.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        // Save items
        for item in bill.items() {
            self.save_item(item).await?;
        }

        // Save splits
        for split in bill.splits() {
            self.save_split(split).await?;
        }

        // Save item splits
        for item in bill.items() {
            for item_split in item.splits() {
                self.save_item_split(item_split).await?;
            }
        }

        Ok(())
    }

    pub async fn find_bill_by_id(
        &mut self,
        id: BillId,
    ) -> Result<Option<Bill>, BillRepositoryError> {
        let bill_row = sqlx::query(
            r#"
            SELECT id, household_id, bill_type_id.map(BillTypeId::from), name, category, period_start, period_end,
                   total_amount_cents, status, split_method, notes, created_by,
                   created_at, confirmed_at, settled_at, blame_json
            FROM bills
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(self.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        let row = match bill_row {
            Some(row) => row,
            None => return Ok(None),
        };

        Ok(Some(self.row_to_bill(row).await?))
    }

    // BillType operations
    pub async fn save_bill_type(
        &mut self,
        bill_type: &BillType,
    ) -> Result<(), BillRepositoryError> {
        let recurrence_json = bill_type
            .recurrence()
            .map(|r| serde_json::to_value(r).unwrap());
        let default_items_json = serde_json::to_value(bill_type.default_items()).unwrap();

        sqlx::query(
            r#"
            INSERT INTO bill_types (id, household_id, name, category, default_split_method,
                                    recurrence_json, default_items_json, is_active, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                category = EXCLUDED.category,
                default_split_method = EXCLUDED.default_split_method,
                recurrence_json = EXCLUDED.recurrence_json,
                default_items_json = EXCLUDED.default_items_json,
                is_active = EXCLUDED.is_active,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(bill_type.id())
        .bind(bill_type.household_id())
        .bind(bill_type.name())
        .bind(bill_type.category().to_string())
        .bind(bill_type.default_split_method().to_string())
        .bind(recurrence_json)
        .bind(default_items_json)
        .bind(bill_type.is_active())
        .bind(bill_type.created_at())
        .bind(bill_type.updated_at())
        .execute(self.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        Ok(())
    }

    pub async fn find_bill_type_by_id(
        &mut self,
        id: BillTypeId,
    ) -> Result<Option<BillType>, BillRepositoryError> {
        let row = sqlx::query(
            r#"
            SELECT id, household_id, name, category, default_split_method,
                   recurrence_json, default_items_json, is_active, created_at, updated_at
            FROM bill_types
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(self.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        match row {
            Some(row) => Ok(Some(self.row_to_bill_type(row)?)),
            None => Ok(None),
        }
    }

    // Household operations are implemented above in the transaction-bound helpers.

    async fn row_to_bill(
        &mut self,
        row: sqlx::postgres::PgRow,
    ) -> Result<Bill, BillRepositoryError> {
        let id: Uuid = row.try_get("id").map_err(BillRepositoryError::Database)?;
        let household_id: Uuid = row
            .try_get("household_id")
            .map_err(BillRepositoryError::Database)?;
        let bill_type_id: Option<Uuid> = row
            .try_get("bill_type_id")
            .map_err(BillRepositoryError::Database)?;
        let name: String = row.try_get("name").map_err(BillRepositoryError::Database)?;
        let category_str: String = row
            .try_get("category")
            .map_err(BillRepositoryError::Database)?;
        let category = category_str
            .parse::<crate::modules::billing::domain::value_objects::BillCategory>()
            .map_err(|_| {
                BillRepositoryError::Database(sqlx::Error::Decode("invalid category".into()))
            })?;
        let period_start: Date = row
            .try_get("period_start")
            .map_err(BillRepositoryError::Database)?;
        let period_end: Date = row
            .try_get("period_end")
            .map_err(BillRepositoryError::Database)?;
        let total_amount_cents: i64 = row
            .try_get("total_amount_cents")
            .map_err(BillRepositoryError::Database)?;
        let status_str: String = row
            .try_get("status")
            .map_err(BillRepositoryError::Database)?;
        let status = status_str
            .parse::<crate::modules::billing::domain::value_objects::BillStatus>()
            .map_err(|_| {
                BillRepositoryError::Database(sqlx::Error::Decode("invalid status".into()))
            })?;
        let split_method_str: String = row
            .try_get("split_method")
            .map_err(BillRepositoryError::Database)?;
        let split_method = split_method_str
            .parse::<crate::modules::billing::domain::value_objects::SplitMethod>()
            .map_err(|_| {
                BillRepositoryError::Database(sqlx::Error::Decode("invalid split_method".into()))
            })?;
        let notes: Option<String> = row
            .try_get("notes")
            .map_err(BillRepositoryError::Database)?;
        let created_by: Uuid = row
            .try_get("created_by")
            .map_err(BillRepositoryError::Database)?;
        let created_at: OffsetDateTime = row
            .try_get("created_at")
            .map_err(BillRepositoryError::Database)?;
        let confirmed_at: Option<OffsetDateTime> = row
            .try_get("confirmed_at")
            .map_err(BillRepositoryError::Database)?;
        let settled_at: Option<OffsetDateTime> = row
            .try_get("settled_at")
            .map_err(BillRepositoryError::Database)?;
        let blame_json: serde_json::Value = row
            .try_get("blame_json")
            .map_err(BillRepositoryError::Database)?;

        let blame: crate::modules::billing::domain::value_objects::BlameInfo =
            serde_json::from_value(blame_json)
                .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        // Load items and splits
        let bill_id = crate::modules::billing::domain::value_objects::BillId::from(id);
        let items = self.find_items_by_bill(bill_id).await?;
        let splits = self.find_splits_by_bill(bill_id).await?;

        Ok(Bill::reconstruct(
            bill_id,
            crate::modules::household::domain::value_objects::HouseholdId::from(household_id),
            bill_type_id.map(BillTypeId::from),
            name,
            category,
            crate::modules::household::domain::value_objects::Period::new(period_start, period_end)
                .unwrap(),
            crate::modules::household::domain::value_objects::Money::from_cents(total_amount_cents),
            status,
            split_method,
            notes,
            crate::modules::household::domain::value_objects::MemberId::from(created_by),
            items,
            splits,
            created_at,
            confirmed_at,
            settled_at,
            blame,
        ))
    }

    async fn save_item(&mut self, item: &BillItem) -> Result<(), BillRepositoryError> {
        let blame_json = serde_json::to_value(item.blame())
            .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        sqlx::query(
            r#"
            INSERT INTO bill_items (id, bill_id.into(), description, quantity, unit_price_cents, total_price_cents,
                                    category, split_method, metadata, blame_json)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            ON CONFLICT (id) DO UPDATE SET
                description = EXCLUDED.description,
                quantity = EXCLUDED.quantity,
                unit_price_cents = EXCLUDED.unit_price_cents,
                total_price_cents = EXCLUDED.total_price_cents,
                category = EXCLUDED.category,
                split_method = EXCLUDED.split_method,
                metadata = EXCLUDED.metadata,
                blame_json = EXCLUDED.blame_json
            "#,
        )
        .bind(item.id())
        .bind(item.bill_id())
        .bind(item.description())
        .bind(item.quantity())
        .bind(item.unit_price().cents())
        .bind(item.total_price().cents())
        .bind(item.category().map(|c| c.to_string()))
        .bind(item.split_method().to_string())
        .bind(item.metadata())
        .bind(blame_json)
        .execute(self.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        Ok(())
    }

    async fn save_split(&mut self, split: &BillSplit) -> Result<(), BillRepositoryError> {
        let blame_json = serde_json::to_value(split.blame())
            .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        sqlx::query(
            r#"
            INSERT INTO bill_splits (id, bill_id.into(), member_id, weight_bps, amount_calculated_cents, is_custom, blame_json)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (id) DO UPDATE SET
                weight_bps = EXCLUDED.weight_bps,
                amount_calculated_cents = EXCLUDED.amount_calculated_cents,
                is_custom = EXCLUDED.is_custom,
                blame_json = EXCLUDED.blame_json
            "#,
        )
        .bind(split.id())
        .bind(split.bill_id())
        .bind(split.member_id())
        .bind(split.weight().basis_points() as i32)
        .bind(split.amount_calculated().cents())
        .bind(split.is_custom())
        .bind(blame_json)
        .execute(self.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        Ok(())
    }

    async fn save_item_split(
        &mut self,
        item_split: &BillItemSplit,
    ) -> Result<(), BillRepositoryError> {
        sqlx::query(
            r#"
            INSERT INTO bill_item_splits (id, bill_item_id, member_id, weight_bps, amount_calculated_cents, is_custom)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (id) DO UPDATE SET
                weight_bps = EXCLUDED.weight_bps,
                amount_calculated_cents = EXCLUDED.amount_calculated_cents,
                is_custom = EXCLUDED.is_custom
            "#,
        )
        .bind(item_split.id())
        .bind(item_split.bill_item_id())
        .bind(item_split.member_id())
        .bind(item_split.weight().basis_points() as i32)
        .bind(item_split.amount_calculated().cents())
        .bind(item_split.is_custom())
        .execute(self.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        Ok(())
    }

    async fn find_items_by_bill(
        &mut self,
        bill_id: crate::modules::billing::domain::value_objects::BillId,
    ) -> Result<Vec<BillItem>, BillRepositoryError> {
        let rows = sqlx::query(
            r#"
            SELECT id, bill_id.into(), description, quantity, unit_price_cents, total_price_cents,
                   category, split_method, metadata, blame_json
            FROM bill_items
            WHERE bill_id = $1
            ORDER BY id
            "#,
        )
        .bind(bill_id)
        .fetch_all(self.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            items.push(self.row_to_item(row).await?);
        }
        Ok(items)
    }

    async fn find_splits_by_bill(
        &mut self,
        bill_id: crate::modules::billing::domain::value_objects::BillId,
    ) -> Result<Vec<BillSplit>, BillRepositoryError> {
        let rows = sqlx::query(
            r#"
            SELECT id, bill_id.into(), member_id, weight_bps, amount_calculated_cents, is_custom, blame_json
            FROM bill_splits
            WHERE bill_id = $1
            "#,
        )
        .bind(bill_id)
        .fetch_all(self.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| self.row_to_split(row))
            .collect::<Result<Vec<_>, _>>()
    }

    async fn row_to_item(
        &mut self,
        row: sqlx::postgres::PgRow,
    ) -> Result<BillItem, BillRepositoryError> {
        let id: Uuid = row.try_get("id").map_err(BillRepositoryError::Database)?;
        let bill_id: Uuid = row
            .try_get("bill_id")
            .map_err(BillRepositoryError::Database)?;
        let description: String = row
            .try_get("description")
            .map_err(BillRepositoryError::Database)?;
        let quantity: rust_decimal::Decimal = row
            .try_get("quantity")
            .map_err(BillRepositoryError::Database)?;
        let unit_price_cents: i64 = row
            .try_get("unit_price_cents")
            .map_err(BillRepositoryError::Database)?;
        let total_price_cents: i64 = row
            .try_get("total_price_cents")
            .map_err(BillRepositoryError::Database)?;
        let category_str: Option<String> = row
            .try_get("category")
            .map_err(BillRepositoryError::Database)?;
        let split_method_str: String = row
            .try_get("split_method")
            .map_err(BillRepositoryError::Database)?;
        let metadata: serde_json::Value = row
            .try_get("metadata")
            .map_err(BillRepositoryError::Database)?;
        let blame_json: serde_json::Value = row
            .try_get("blame_json")
            .map_err(BillRepositoryError::Database)?;

        let category = category_str.and_then(|c| {
            c.parse::<crate::modules::billing::domain::value_objects::ItemCategory>()
                .ok()
        });
        let split_method = split_method_str
            .parse::<crate::modules::billing::domain::value_objects::SplitMethod>()
            .map_err(|_| {
                BillRepositoryError::Database(sqlx::Error::Decode("invalid split_method".into()))
            })?;
        let blame: crate::modules::billing::domain::value_objects::BlameInfo =
            serde_json::from_value(blame_json)
                .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        // Load item splits
        let item_splits = self
            .find_item_splits_by_item_sync(BillItemId::from(id))
            .await?;

        Ok(BillItem::reconstruct(
            BillItemId::from(id),
            bill_id.into(),
            description,
            quantity,
            crate::modules::household::domain::value_objects::Money::from_cents(unit_price_cents),
            crate::modules::household::domain::value_objects::Money::from_cents(total_price_cents),
            category,
            split_method,
            item_splits,
            metadata,
            blame,
        ))
    }

    fn row_to_split(&self, row: sqlx::postgres::PgRow) -> Result<BillSplit, BillRepositoryError> {
        let id: Uuid = row.try_get("id").map_err(BillRepositoryError::Database)?;
        let bill_id: Uuid = row
            .try_get("bill_id")
            .map_err(BillRepositoryError::Database)?;
        let member_id: Uuid = row
            .try_get("member_id")
            .map_err(BillRepositoryError::Database)?;
        let weight_bps: i32 = row
            .try_get("weight_bps")
            .map_err(BillRepositoryError::Database)?;
        let amount_calculated_cents: i64 = row
            .try_get("amount_calculated_cents")
            .map_err(BillRepositoryError::Database)?;
        let is_custom: bool = row
            .try_get("is_custom")
            .map_err(BillRepositoryError::Database)?;
        let blame_json: serde_json::Value = row
            .try_get("blame_json")
            .map_err(BillRepositoryError::Database)?;

        let weight = crate::modules::household::domain::value_objects::Weight::from_basis_points(
            weight_bps as u32,
        )
        .map_err(|_| BillRepositoryError::Database(sqlx::Error::Decode("invalid weight".into())))?;
        let blame: crate::modules::billing::domain::value_objects::BlameInfo =
            serde_json::from_value(blame_json)
                .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        Ok(BillSplit::reconstruct(
            BillSplitId::from(id),
            BillId::from(bill_id),
            MemberId::from(member_id),
            weight,
            crate::modules::household::domain::value_objects::Money::from_cents(
                amount_calculated_cents,
            ),
            is_custom,
            blame,
        ))
    }

    async fn find_item_splits_by_item_sync(
        &mut self,
        item_id: BillItemId,
    ) -> Result<Vec<BillItemSplit>, BillRepositoryError> {
        let rows = sqlx::query(
            r#"
            SELECT id, bill_item_id, member_id, weight_bps, amount_calculated_cents, is_custom
            FROM bill_item_splits
            WHERE bill_item_id = $1
            "#,
        )
        .bind(item_id)
        .fetch_all(self.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| {
                let id: Uuid = row.try_get("id").map_err(BillRepositoryError::Database)?;
                let bill_item_id: Uuid = row
                    .try_get("bill_item_id")
                    .map_err(BillRepositoryError::Database)?;
                let member_id: Uuid = row
                    .try_get("member_id")
                    .map_err(BillRepositoryError::Database)?;
                let weight_bps: i32 = row
                    .try_get("weight_bps")
                    .map_err(BillRepositoryError::Database)?;
                let amount_calculated_cents: i64 = row
                    .try_get("amount_calculated_cents")
                    .map_err(BillRepositoryError::Database)?;
                let is_custom: bool = row
                    .try_get("is_custom")
                    .map_err(BillRepositoryError::Database)?;

                let weight =
                    crate::modules::household::domain::value_objects::Weight::from_basis_points(
                        weight_bps as u32,
                    )
                    .map_err(|_| {
                        BillRepositoryError::Database(sqlx::Error::Decode("invalid weight".into()))
                    })?;

                Ok(BillItemSplit::reconstruct(
                    BillItemSplitId::from(id),
                    BillItemId::from(bill_item_id),
                    MemberId::from(member_id),
                    weight,
                    crate::modules::household::domain::value_objects::Money::from_cents(
                        amount_calculated_cents,
                    ),
                    is_custom,
                ))
            })
            .collect::<Result<Vec<_>, _>>()
    }

    fn row_to_bill_type(
        &self,
        row: sqlx::postgres::PgRow,
    ) -> Result<BillType, BillRepositoryError> {
        use crate::modules::household::domain::value_objects::HouseholdId;
        use Uuid;

        let id: Uuid = row.try_get("id").map_err(BillRepositoryError::Database)?;
        let household_id: Uuid = row
            .try_get("household_id")
            .map_err(BillRepositoryError::Database)?;
        let name: String = row.try_get("name").map_err(BillRepositoryError::Database)?;
        let category_str: String = row
            .try_get("category")
            .map_err(BillRepositoryError::Database)?;
        let category = category_str
            .parse::<crate::modules::billing::domain::value_objects::BillCategory>()
            .map_err(|_| {
                BillRepositoryError::Database(sqlx::Error::Decode("invalid category".into()))
            })?;
        let default_split_method_str: String = row
            .try_get("default_split_method")
            .map_err(BillRepositoryError::Database)?;
        let default_split_method = default_split_method_str
            .parse::<crate::modules::billing::domain::value_objects::SplitMethod>()
            .map_err(|_| {
                BillRepositoryError::Database(sqlx::Error::Decode("invalid split_method".into()))
            })?;
        let recurrence_json: Option<serde_json::Value> = row
            .try_get("recurrence_json")
            .map_err(BillRepositoryError::Database)?;
        let default_items_json: serde_json::Value = row
            .try_get("default_items_json")
            .map_err(BillRepositoryError::Database)?;
        let is_active: bool = row
            .try_get("is_active")
            .map_err(BillRepositoryError::Database)?;
        let created_at: OffsetDateTime = row
            .try_get("created_at")
            .map_err(BillRepositoryError::Database)?;
        let updated_at: OffsetDateTime = row
            .try_get("updated_at")
            .map_err(BillRepositoryError::Database)?;

        let recurrence = recurrence_json.and_then(|v| serde_json::from_value(v).ok());
        let default_items: Vec<crate::modules::billing::domain::aggregates::BillTypeItem> =
            serde_json::from_value(default_items_json)
                .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        Ok(BillType::reconstruct(
            BillTypeId::from(id),
            HouseholdId::from(household_id),
            name,
            category,
            default_split_method,
            recurrence,
            default_items,
            is_active,
            created_at,
            updated_at,
        ))
    }
}

#[async_trait::async_trait]
impl crate::modules::billing::application::ports::UnitOfWork for BillingUnitOfWork {
    type BillRepo = Self;
    type BillTypeRepo = Self;
    type HouseholdRepo = Self;
    type MemberRepo = Self;

    async fn bill_repo(&mut self) -> &mut Self::BillRepo {
        self
    }
    async fn bill_type_repo(&mut self) -> &mut Self::BillTypeRepo {
        self
    }
    async fn household_repo(&mut self) -> &mut Self::HouseholdRepo {
        self
    }
    async fn member_repo(&mut self) -> &mut Self::MemberRepo {
        self
    }
    async fn commit(self) -> Result<(), sqlx::Error> {
        self.commit().await
    }
    async fn rollback(self) -> Result<(), sqlx::Error> {
        self.rollback().await
    }

    fn transaction(&mut self) -> Option<&mut Transaction<'static, sqlx::Postgres>> {
        self.transaction()
    }
}

// Implement BillRepository for BillingUnitOfWork
#[async_trait::async_trait]
impl crate::modules::billing::domain::repositories::BillRepository for BillingUnitOfWork {
    async fn save(&self, bill: &Bill) -> Result<(), BillRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.save_bill(bill).await
    }

    async fn find_by_id(
        &self,
        id: crate::modules::billing::domain::value_objects::BillId,
    ) -> Result<Option<Bill>, BillRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.find_bill_by_id(id).await
    }

    async fn find_by_id_with_relations(
        &self,
        id: crate::modules::billing::domain::value_objects::BillId,
    ) -> Result<
        Option<crate::modules::billing::domain::repositories::BillWithRelations>,
        BillRepositoryError,
    > {
        let bill =
            <Self as crate::modules::billing::domain::repositories::BillRepository>::find_by_id(
                self, id,
            )
            .await?;
        if bill.is_none() {
            return Ok(None);
        }
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        let items = this.find_items_by_bill(id).await?;
        let splits = this.find_splits_by_bill(id).await?;
        Ok(Some(
            crate::modules::billing::domain::repositories::BillWithRelations {
                bill: bill.unwrap(),
                items,
                splits,
            },
        ))
    }

    async fn list(
        &self,
        filter: crate::modules::billing::domain::repositories::BillFilter,
    ) -> Result<Vec<Bill>, BillRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        let rows = sqlx::query(
            r#"
            SELECT id, household_id, bill_type_id.map(BillTypeId::from), name, category, period_start, period_end,
                   total_amount_cents, status, split_method, notes, created_by,
                   created_at, confirmed_at, settled_at, blame_json
            FROM bills
            WHERE household_id = $1
            ORDER BY created_at DESC
            LIMIT $2
            "#,
        )
        .bind(Uuid::from(filter.household_id))
        .bind(filter.limit as i64)
        .fetch_all(this.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        let mut bills = Vec::with_capacity(rows.len());
        for row in rows {
            bills.push(this.row_to_bill(row).await?);
        }
        Ok(bills)
    }

    async fn get_monthly_balances(
        &self,
        household_id: crate::modules::household::domain::value_objects::HouseholdId,
        month: time::Date,
    ) -> Result<
        Vec<crate::modules::billing::domain::repositories::UserBalanceDto>,
        BillRepositoryError,
    > {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        let uuid: Uuid = household_id.into();
        let start_of_month =
            time::Date::from_calendar_date(month.year(), month.month(), 1).unwrap();
        let end_of_month = if month.month() == time::Month::December {
            time::Date::from_calendar_date(month.year() + 1, time::Month::January, 1)
                .unwrap()
                .previous_day()
                .unwrap()
        } else {
            time::Date::from_calendar_date(month.year(), month.month().next(), 1)
                .unwrap()
                .previous_day()
                .unwrap()
        };

        let rows = sqlx::query(
            r#"
            SELECT 
                m.user_id,
                m.id as member_id,
                m.name,
                COALESCE(SUM(bs.amount_calculated_cents), 0) as total_owed_cents,
                0 as total_paid_cents
            FROM members m
            LEFT JOIN bill_splits bs ON m.id = bs.member_id
            LEFT JOIN bills b ON bs.bill_id = b.id
            WHERE m.household_id = $1
              AND m.left_at IS NULL
              AND (b.period_start >= $2 AND b.period_end <= $3 OR b.id IS NULL)
            GROUP BY m.user_id, m.id, m.name
            "#,
        )
        .bind(uuid)
        .bind(start_of_month)
        .bind(end_of_month)
        .fetch_all(this.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| {
                let user_id: Uuid = row
                    .try_get("user_id")
                    .map_err(BillRepositoryError::Database)?;
                let member_id: Uuid = row
                    .try_get("member_id")
                    .map_err(BillRepositoryError::Database)?;
                let name: String = row.try_get("name").map_err(BillRepositoryError::Database)?;
                let total_owed_cents: i64 = row
                    .try_get("total_owed_cents")
                    .map_err(BillRepositoryError::Database)?;
                let total_paid_cents: i64 = row
                    .try_get("total_paid_cents")
                    .map_err(BillRepositoryError::Database)?;

                Ok(
                    crate::modules::billing::domain::repositories::UserBalanceDto {
                        user_id: user_id.into(),
                        member_id: member_id.into(),
                        name,
                        total_owed:
                            crate::modules::household::domain::value_objects::Money::from_cents(
                                total_owed_cents,
                            ),
                        total_paid:
                            crate::modules::household::domain::value_objects::Money::from_cents(
                                total_paid_cents,
                            ),
                        balance:
                            crate::modules::household::domain::value_objects::Money::from_cents(
                                total_owed_cents - total_paid_cents,
                            ),
                    },
                )
            })
            .collect::<Result<Vec<_>, _>>()
    }

    async fn get_spending_by_category(
        &self,
        household_id: crate::modules::household::domain::value_objects::HouseholdId,
        period: crate::modules::household::domain::value_objects::Period,
    ) -> Result<
        Vec<crate::modules::billing::domain::repositories::CategorySpendingDto>,
        BillRepositoryError,
    > {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        let uuid: Uuid = household_id.into();

        let rows = sqlx::query(
            r#"
            SELECT 
                category,
                SUM(total_amount_cents) as total_amount_cents,
                COUNT(*) as bill_count
            FROM bills
            WHERE household_id = $1
              AND period_start >= $2
              AND period_end <= $3
            GROUP BY category
            ORDER BY total_amount_cents DESC
            "#,
        )
        .bind(uuid)
        .bind(period.start())
        .bind(period.end())
        .fetch_all(this.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| {
                let category_str: String = row
                    .try_get("category")
                    .map_err(BillRepositoryError::Database)?;
                let category = category_str
                    .parse::<crate::modules::billing::domain::value_objects::BillCategory>()
                    .map_err(|_| {
                        BillRepositoryError::Database(sqlx::Error::Decode(
                            "invalid category".into(),
                        ))
                    })?;
                let total_amount_cents: i64 = row
                    .try_get("total_amount_cents")
                    .map_err(BillRepositoryError::Database)?;
                let bill_count: i64 = row
                    .try_get("bill_count")
                    .map_err(BillRepositoryError::Database)?;

                Ok(
                    crate::modules::billing::domain::repositories::CategorySpendingDto {
                        category,
                        total_amount:
                            crate::modules::household::domain::value_objects::Money::from_cents(
                                total_amount_cents,
                            ),
                        bill_count: bill_count as u32,
                    },
                )
            })
            .collect::<Result<Vec<_>, _>>()
    }

    async fn find_by_bill_type(
        &self,
        bill_type_id: crate::modules::billing::domain::value_objects::BillTypeId,
    ) -> Result<Vec<Bill>, BillRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        let rows = sqlx::query(
            r#"
            SELECT id, household_id, bill_type_id.map(BillTypeId::from), name, category, period_start, period_end,
                   total_amount_cents, status, split_method, notes, created_by,
                   created_at, confirmed_at, settled_at, blame_json
            FROM bills
            WHERE bill_type_id = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(bill_type_id)
        .fetch_all(this.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        let mut bills = Vec::with_capacity(rows.len());
        for row in rows {
            bills.push(this.row_to_bill(row).await?);
        }
        Ok(bills)
    }
}

// Implement BillTypeRepository for BillingUnitOfWork
#[async_trait::async_trait]
impl crate::modules::billing::domain::repositories::BillTypeRepository for BillingUnitOfWork {
    async fn save(&self, bill_type: &BillType) -> Result<(), BillRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.save_bill_type(bill_type).await
    }

    async fn find_by_id(
        &self,
        id: crate::modules::billing::domain::value_objects::BillTypeId,
    ) -> Result<Option<BillType>, BillRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.find_bill_type_by_id(id).await
    }

    async fn list_active(
        &self,
        household_id: crate::modules::household::domain::value_objects::HouseholdId,
    ) -> Result<Vec<BillType>, BillRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        let uuid: Uuid = household_id.into();
        let rows = sqlx::query(
            r#"
            SELECT id, household_id, name, category, default_split_method,
                   recurrence_json, default_items_json, is_active, created_at, updated_at
            FROM bill_types
            WHERE household_id = $1 AND is_active = true
            ORDER BY created_at DESC
            "#,
        )
        .bind(uuid)
        .fetch_all(this.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| this.row_to_bill_type(row))
            .collect::<Result<Vec<_>, _>>()
    }

    async fn find_by_category(
        &self,
        household_id: crate::modules::household::domain::value_objects::HouseholdId,
        category: crate::modules::billing::domain::value_objects::BillCategory,
    ) -> Result<Vec<BillType>, BillRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        let uuid: Uuid = household_id.into();
        let rows = sqlx::query(
            r#"
            SELECT id, household_id, name, category, default_split_method,
                   recurrence_json, default_items_json, is_active, created_at, updated_at
            FROM bill_types
            WHERE household_id = $1 AND category = $2 AND is_active = true
            ORDER BY created_at DESC
            "#,
        )
        .bind(uuid)
        .bind(category.to_string())
        .fetch_all(this.conn())
        .await
        .map_err(BillRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| this.row_to_bill_type(row))
            .collect::<Result<Vec<_>, _>>()
    }
}

// Implement HouseholdRepository for BillingUnitOfWork
#[async_trait::async_trait]
impl crate::modules::household::domain::repositories::HouseholdRepository for BillingUnitOfWork {
    async fn save(&self, household: &Household) -> Result<(), HouseholdRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.save_household(household).await
    }

    async fn find_by_id(
        &self,
        id: &HouseholdId,
    ) -> Result<Option<Household>, HouseholdRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.find_household_by_id(id).await
    }

    async fn find_by_user_id(
        &self,
        user_id: &UserId,
    ) -> Result<Option<Household>, HouseholdRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.find_household_by_user_id(user_id).await
    }

    async fn find_all(&self) -> Result<Vec<Household>, HouseholdRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.find_all_households().await
    }
}

// Implement MemberRepository for BillingUnitOfWork
#[async_trait::async_trait]
impl crate::modules::household::domain::repositories::MemberRepository for BillingUnitOfWork {
    async fn save(&self, member: &Member) -> Result<(), HouseholdRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.save_member(member).await
    }

    async fn find_by_id(&self, id: &MemberId) -> Result<Option<Member>, HouseholdRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.find_member_by_id(id).await
    }

    async fn find_by_household(
        &self,
        household_id: &HouseholdId,
    ) -> Result<Vec<Member>, HouseholdRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.find_members_by_household(household_id).await
    }

    async fn find_by_user_id(
        &self,
        user_id: &UserId,
    ) -> Result<Option<Member>, HouseholdRepositoryError> {
        let this = unsafe { &mut *(self as *const Self as *mut Self) };
        this.find_member_by_user_id(user_id).await
    }
}

// Safety: BillingUnitOfWork is only used within a single-threaded context (handlers hold &mut self)
unsafe impl Send for BillingUnitOfWork {}
unsafe impl Sync for BillingUnitOfWork {}
