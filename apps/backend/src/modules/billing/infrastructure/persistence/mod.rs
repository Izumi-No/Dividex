use crate::modules::billing::application::ports::{BillRepository, BillTypeRepository};
use crate::modules::billing::domain::aggregates::{Bill, BillType};
use crate::modules::billing::domain::entities::{BillItem, BillItemSplit, BillSplit};
use crate::modules::billing::domain::repositories::{
    BillFilter, BillRepositoryError, BillWithRelations, CategorySpendingDto, UserBalanceDto,
};
use crate::modules::billing::domain::value_objects::{
    BillCategory, BillId, BillItemId, BillItemSplitId, BillSplitId, BillStatus, BillTypeId,
    BlameInfo, ItemCategory, SplitMethod,
};
use crate::modules::household::domain::value_objects::{
    HouseholdId, MemberId, Money, Period, Weight,
};
use async_trait::async_trait;
use rust_decimal::Decimal;
use sqlx::{PgPool, Row, Transaction, types::uuid::Uuid};
use time::{Date, OffsetDateTime};

pub mod unit_of_work;

pub use unit_of_work::{BillingUnitOfWork, BillingUnitOfWorkFactory};

// Helper structs for list() - single query with JOINs
struct BillRowData {
    id: Uuid,
    household_id: Uuid,
    bill_type_id: Option<Uuid>,
    name: String,
    category: BillCategory,
    period_start: Date,
    period_end: Date,
    total_amount_cents: i64,
    status: BillStatus,
    split_method: SplitMethod,
    notes: Option<String>,
    created_by: Uuid,
    created_at: OffsetDateTime,
    confirmed_at: Option<OffsetDateTime>,
    settled_at: Option<OffsetDateTime>,
    blame: BlameInfo,
}

struct BillSplitRowData {
    id: Uuid,
    bill_id: Uuid,
    member_id: Uuid,
    weight_bps: i32,
    amount_calculated_cents: i64,
    is_custom: bool,
    blame: BlameInfo,
}

struct BillItemRowData {
    id: Uuid,
    bill_id: Uuid,
    description: String,
    quantity: Decimal,
    unit_price_cents: i64,
    total_price_cents: i64,
    category: Option<ItemCategory>,
    split_method: SplitMethod,
    metadata: serde_json::Value,
    blame: BlameInfo,
}

struct BillItemSplitRowData {
    id: Uuid,
    bill_item_id: Uuid,
    member_id: Uuid,
    weight_bps: i32,
    amount_calculated_cents: i64,
    is_custom: bool,
}

pub struct SqlxBillRepository {
    pool: PgPool,
}

impl SqlxBillRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn extract_bill_row(
        &self,
        row: &sqlx::postgres::PgRow,
    ) -> Result<BillRowData, BillRepositoryError> {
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
        let category = category_str.parse::<BillCategory>().map_err(|_| {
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
        let status = status_str.parse::<BillStatus>().map_err(|_| {
            BillRepositoryError::Database(sqlx::Error::Decode("invalid status".into()))
        })?;
        let split_method_str: String = row
            .try_get("split_method")
            .map_err(BillRepositoryError::Database)?;
        let split_method = split_method_str.parse::<SplitMethod>().map_err(|_| {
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
        let blame: BlameInfo = serde_json::from_value(blame_json)
            .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        Ok(BillRowData {
            id,
            household_id,
            bill_type_id,
            name,
            category,
            period_start,
            period_end,
            total_amount_cents,
            status,
            split_method,
            notes,
            created_by,
            created_at,
            confirmed_at,
            settled_at,
            blame,
        })
    }

    fn extract_bill_split_row(
        &self,
        row: &sqlx::postgres::PgRow,
    ) -> Result<Option<BillSplitRowData>, BillRepositoryError> {
        let split_id_opt: Option<Uuid> = row.try_get("split_id").ok();
        if split_id_opt.is_none() {
            return Ok(None);
        }
        let id = split_id_opt.unwrap();
        let bill_id: Uuid = row
            .try_get("split_bill_id")
            .map_err(BillRepositoryError::Database)?;
        let member_id: Uuid = row
            .try_get("split_member_id")
            .map_err(BillRepositoryError::Database)?;
        let weight_bps: i32 = row
            .try_get("split_weight_bps")
            .map_err(BillRepositoryError::Database)?;
        let amount_calculated_cents: i64 = row
            .try_get("split_amount_calculated_cents")
            .map_err(BillRepositoryError::Database)?;
        let is_custom: bool = row
            .try_get("split_is_custom")
            .map_err(BillRepositoryError::Database)?;
        let blame_json: serde_json::Value = row
            .try_get("split_blame_json")
            .map_err(BillRepositoryError::Database)?;
        let blame: BlameInfo = serde_json::from_value(blame_json)
            .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        Ok(Some(BillSplitRowData {
            id,
            bill_id,
            member_id,
            weight_bps,
            amount_calculated_cents,
            is_custom,
            blame,
        }))
    }

    fn extract_bill_item_row(
        &self,
        row: &sqlx::postgres::PgRow,
    ) -> Result<Option<BillItemRowData>, BillRepositoryError> {
        let item_id_opt: Option<Uuid> = row.try_get("item_id").ok();
        if item_id_opt.is_none() {
            return Ok(None);
        }
        let id = item_id_opt.unwrap();
        let bill_id: Uuid = row
            .try_get("item_bill_id")
            .map_err(BillRepositoryError::Database)?;
        let description: String = row
            .try_get("item_description")
            .map_err(BillRepositoryError::Database)?;
        let quantity: Decimal = row
            .try_get("item_quantity")
            .map_err(BillRepositoryError::Database)?;
        let unit_price_cents: i64 = row
            .try_get("item_unit_price_cents")
            .map_err(BillRepositoryError::Database)?;
        let total_price_cents: i64 = row
            .try_get("item_total_price_cents")
            .map_err(BillRepositoryError::Database)?;
        let category_str: Option<String> = row
            .try_get("item_category")
            .map_err(BillRepositoryError::Database)?;
        let split_method_str: String = row
            .try_get("item_split_method")
            .map_err(BillRepositoryError::Database)?;
        let metadata: serde_json::Value = row
            .try_get("item_metadata")
            .map_err(BillRepositoryError::Database)?;
        let blame_json: serde_json::Value = row
            .try_get("item_blame_json")
            .map_err(BillRepositoryError::Database)?;

        let category = category_str.and_then(|c| c.parse::<ItemCategory>().ok());
        let split_method = split_method_str.parse::<SplitMethod>().map_err(|_| {
            BillRepositoryError::Database(sqlx::Error::Decode("invalid split_method".into()))
        })?;
        let blame: BlameInfo = serde_json::from_value(blame_json)
            .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        Ok(Some(BillItemRowData {
            id,
            bill_id,
            description,
            quantity,
            unit_price_cents,
            total_price_cents,
            category,
            split_method,
            metadata,
            blame,
        }))
    }

    fn extract_bill_item_split_row(
        &self,
        row: &sqlx::postgres::PgRow,
    ) -> Result<Option<BillItemSplitRowData>, BillRepositoryError> {
        let item_split_id_opt: Option<Uuid> = row.try_get("item_split_id").ok();
        if item_split_id_opt.is_none() {
            return Ok(None);
        }
        let id = item_split_id_opt.unwrap();
        let bill_item_id: Uuid = row
            .try_get("item_split_bill_item_id")
            .map_err(BillRepositoryError::Database)?;
        let member_id: Uuid = row
            .try_get("item_split_member_id")
            .map_err(BillRepositoryError::Database)?;
        let weight_bps: i32 = row
            .try_get("item_split_weight_bps")
            .map_err(BillRepositoryError::Database)?;
        let amount_calculated_cents: i64 = row
            .try_get("item_split_amount_calculated_cents")
            .map_err(BillRepositoryError::Database)?;
        let is_custom: bool = row
            .try_get("item_split_is_custom")
            .map_err(BillRepositoryError::Database)?;

        Ok(Some(BillItemSplitRowData {
            id,
            bill_item_id,
            member_id,
            weight_bps,
            amount_calculated_cents,
            is_custom,
        }))
    }

    fn build_split(&self, data: BillSplitRowData) -> Result<BillSplit, BillRepositoryError> {
        let weight = crate::modules::household::domain::value_objects::Weight::from_basis_points(
            data.weight_bps as u32,
        )
        .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;
        Ok(BillSplit::reconstruct(
            BillSplitId::from(data.id),
            BillId::from(data.bill_id),
            crate::modules::household::domain::value_objects::MemberId::from(data.member_id),
            weight,
            crate::modules::household::domain::value_objects::Money::from_cents(
                data.amount_calculated_cents,
            ),
            data.is_custom,
            data.blame,
        ))
    }

    fn build_item_split(
        &self,
        data: BillItemSplitRowData,
    ) -> Result<BillItemSplit, BillRepositoryError> {
        let weight = crate::modules::household::domain::value_objects::Weight::from_basis_points(
            data.weight_bps as u32,
        )
        .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;
        Ok(BillItemSplit::reconstruct(
            BillItemSplitId::from(data.id),
            BillItemId::from(data.bill_item_id),
            crate::modules::household::domain::value_objects::MemberId::from(data.member_id),
            weight,
            crate::modules::household::domain::value_objects::Money::from_cents(
                data.amount_calculated_cents,
            ),
            data.is_custom,
        ))
    }

    async fn build_item(
        &self,
        item_data: BillItemRowData,
        item_splits: Vec<BillItemSplit>,
    ) -> Result<BillItem, BillRepositoryError> {
        Ok(BillItem::reconstruct(
            BillItemId::from(item_data.id),
            BillId::from(item_data.bill_id),
            item_data.description,
            item_data.quantity,
            crate::modules::household::domain::value_objects::Money::from_cents(
                item_data.unit_price_cents,
            ),
            crate::modules::household::domain::value_objects::Money::from_cents(
                item_data.total_price_cents,
            ),
            item_data.category,
            item_data.split_method,
            item_splits,
            item_data.metadata,
            item_data.blame,
        ))
    }

    async fn build_bill(
        &self,
        bill_data: BillRowData,
        items: Vec<BillItem>,
        splits: Vec<BillSplit>,
    ) -> Result<Bill, BillRepositoryError> {
        Ok(Bill::reconstruct(
            BillId::from(bill_data.id),
            crate::modules::household::domain::value_objects::HouseholdId::from(
                bill_data.household_id,
            ),
            bill_data.bill_type_id.map(BillTypeId::from),
            bill_data.name,
            bill_data.category,
            crate::modules::household::domain::value_objects::Period::new(
                bill_data.period_start,
                bill_data.period_end,
            )
            .unwrap(),
            crate::modules::household::domain::value_objects::Money::from_cents(
                bill_data.total_amount_cents,
            ),
            bill_data.status,
            bill_data.split_method,
            bill_data.notes,
            crate::modules::household::domain::value_objects::MemberId::from(bill_data.created_by),
            items,
            splits,
            bill_data.created_at,
            bill_data.confirmed_at,
            bill_data.settled_at,
            bill_data.blame,
        ))
    }
}

#[async_trait]
impl BillRepository for SqlxBillRepository {
    async fn save(&self, bill: &Bill) -> Result<(), BillRepositoryError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(BillRepositoryError::Database)?;

        // Save bill
        self.save_bill(&mut tx, bill).await?;

        // Save items
        for item in bill.items() {
            self.save_item(&mut tx, item).await?;
        }

        // Save splits
        for split in bill.splits() {
            self.save_split(&mut tx, split).await?;
        }

        // Save item splits
        for item in bill.items() {
            for item_split in item.splits() {
                self.save_item_split(&mut tx, item_split).await?;
            }
        }

        tx.commit().await.map_err(BillRepositoryError::Database)?;
        Ok(())
    }

    async fn find_by_id(&self, id: BillId) -> Result<Option<Bill>, BillRepositoryError> {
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
        .fetch_optional(&self.pool)
        .await
        .map_err(BillRepositoryError::Database)?;

        let row = match bill_row {
            Some(row) => row,
            None => return Ok(None),
        };

        Ok(Some(self.row_to_bill(row).await?))
    }

    async fn find_by_id_with_relations(
        &self,
        id: BillId,
    ) -> Result<Option<BillWithRelations>, BillRepositoryError> {
        let bill =
            <Self as crate::modules::billing::domain::repositories::BillRepository>::find_by_id(
                self, id,
            )
            .await?;
        if bill.is_none() {
            return Ok(None);
        }

        let items = self.find_items_by_bill(id).await?;
        let splits = self.find_splits_by_bill(id).await?;

        Ok(Some(BillWithRelations {
            bill: bill.unwrap(),
            items,
            splits,
        }))
    }

    async fn list(&self, filter: BillFilter) -> Result<Vec<Bill>, BillRepositoryError> {
        // Single query with JOINs to avoid N+1
        // We fetch bills, their items, bill splits, and item splits in one query
        let mut qb = sqlx::QueryBuilder::<sqlx::Postgres>::new(
            r#"
            SELECT
                b.id, b.household_id, b.bill_type_id.map(BillTypeId::from), b.name, b.category,
                b.period_start, b.period_end, b.total_amount_cents, b.status, b.split_method,
                b.notes, b.created_by, b.created_at, b.confirmed_at, b.settled_at, b.blame_json,
                bi.id as item_id, bi.bill_id as item_bill_id, bi.description as item_description,
                bi.quantity as item_quantity, bi.unit_price_cents as item_unit_price_cents,
                bi.total_price_cents as item_total_price_cents, bi.category as item_category,
                bi.split_method as item_split_method, bi.metadata as item_metadata, bi.blame_json as item_blame_json,
                bis.id as split_id, bis.bill_id as split_bill_id, bis.member_id as split_member_id,
                bis.weight_bps as split_weight_bps, bis.amount_calculated_cents as split_amount_calculated_cents,
                bis.is_custom as split_is_custom, bis.blame_json as split_blame_json,
                bis2.id as item_split_id, bis2.bill_item_id as item_split_bill_item_id,
                bis2.member_id as item_split_member_id, bis2.weight_bps as item_split_weight_bps,
                bis2.amount_calculated_cents as item_split_amount_calculated_cents,
                bis2.is_custom as item_split_is_custom
            FROM bills b
            LEFT JOIN bill_items bi ON b.id = bi.bill_id
            LEFT JOIN bill_splits bis ON b.id = bis.bill_id
            LEFT JOIN bill_item_splits bis2 ON bi.id = bis2.bill_item_id
            WHERE b.household_id = "#,
        );
        qb.push_bind(Uuid::from(filter.household_id));

        if let Some(bill_type_id) = filter.bill_type_id {
            qb.push(" AND b.bill_type_id = ").push_bind(bill_type_id);
        }

        if let Some(category) = filter.category {
            qb.push(" AND b.category = ")
                .push_bind(category.to_string());
        }

        if let Some(status) = filter.status {
            qb.push(" AND b.status = ").push_bind(status.to_string());
        }

        if let Some(period_start) = filter.period_start {
            qb.push(" AND b.period_start >= ").push_bind(period_start);
        }

        if let Some(period_end) = filter.period_end {
            qb.push(" AND b.period_end <= ").push_bind(period_end);
        }

        if let Some(created_by) = filter.created_by {
            qb.push(" AND b.created_by = ").push_bind(created_by);
        }

        qb.push(" ORDER BY b.created_at DESC, bi.id, bis.id, bis2.id");

        if let Some(cursor) = filter.cursor {
            qb.push(" AND b.id < ").push_bind(cursor);
        }

        qb.push(" LIMIT ").push_bind(filter.limit as i64);

        let rows = qb
            .build()
            .fetch_all(&self.pool)
            .await
            .map_err(BillRepositoryError::Database)?;

        // Group by bill_id, then by item_id
        use crate::modules::billing::domain::value_objects::{BillId, BillItemId};
        use std::collections::{HashMap, hash_map::Entry};

        struct BillGroup {
            bill_data: BillRowData,
            items: HashMap<BillItemId, ItemGroup>,
            splits: Vec<BillSplit>,
        }

        struct ItemGroup {
            item_data: BillItemRowData,
            item_splits: Vec<BillItemSplit>,
        }

        let mut bill_map: HashMap<BillId, BillGroup> = HashMap::new();

        for row in rows {
            let bill_id: Uuid = row.try_get("id").map_err(BillRepositoryError::Database)?;
            let bill_id = BillId::from(bill_id);

            let bill_group = match bill_map.entry(bill_id) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => {
                    let bill_data = self.extract_bill_row(&row)?;
                    e.insert(BillGroup {
                        bill_data,
                        items: HashMap::new(),
                        splits: Vec::new(),
                    })
                }
            };

            // Add bill split if present
            if let Some(split_data) = self.extract_bill_split_row(&row)? {
                bill_group.splits.push(self.build_split(split_data)?);
            }

            // Add item if present
            if let Some(item_data) = self.extract_bill_item_row(&row)? {
                let item_id = BillItemId::from(item_data.id);
                let item_group = match bill_group.items.entry(item_id) {
                    Entry::Occupied(e) => e.into_mut(),
                    Entry::Vacant(e) => e.insert(ItemGroup {
                        item_data,
                        item_splits: Vec::new(),
                    }),
                };

                // Add item split if present
                if let Some(item_split_data) = self.extract_bill_item_split_row(&row)? {
                    item_group
                        .item_splits
                        .push(self.build_item_split(item_split_data)?);
                }
            }
        }

        // Reconstruct bills from grouped data
        let mut bills = Vec::with_capacity(bill_map.len());
        for (_, group) in bill_map {
            let mut items = Vec::with_capacity(group.items.len());
            for (_, item_group) in group.items {
                let item = self
                    .build_item(item_group.item_data, item_group.item_splits)
                    .await?;
                items.push(item);
            }
            let bill = self
                .build_bill(group.bill_data, items, group.splits)
                .await?;
            bills.push(bill);
        }

        Ok(bills)
    }

    async fn get_monthly_balances(
        &self,
        household_id: HouseholdId,
        month: Date,
    ) -> Result<Vec<UserBalanceDto>, BillRepositoryError> {
        let uuid: Uuid = household_id.into();
        let start_of_month = Date::from_calendar_date(month.year(), month.month(), 1).unwrap();
        let end_of_month = if month.month() == time::Month::December {
            Date::from_calendar_date(month.year() + 1, time::Month::January, 1)
                .unwrap()
                .previous_day()
                .unwrap()
        } else {
            Date::from_calendar_date(month.year(), month.month().next(), 1)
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
        .fetch_all(&self.pool)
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

                Ok(UserBalanceDto {
                    user_id: user_id.into(),
                    member_id: member_id.into(),
                    name,
                    total_owed: Money::from_cents(total_owed_cents),
                    total_paid: Money::from_cents(total_paid_cents),
                    balance: Money::from_cents(total_owed_cents - total_paid_cents),
                })
            })
            .collect::<Result<Vec<_>, _>>()
    }

    async fn get_spending_by_category(
        &self,
        household_id: HouseholdId,
        period: Period,
    ) -> Result<Vec<CategorySpendingDto>, BillRepositoryError> {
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
        .fetch_all(&self.pool)
        .await
        .map_err(BillRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| {
                let category_str: String = row
                    .try_get("category")
                    .map_err(BillRepositoryError::Database)?;
                let category = category_str.parse::<BillCategory>().map_err(|_| {
                    BillRepositoryError::Database(sqlx::Error::Decode("invalid category".into()))
                })?;
                let total_amount_cents: i64 = row
                    .try_get("total_amount_cents")
                    .map_err(BillRepositoryError::Database)?;
                let bill_count: i64 = row
                    .try_get("bill_count")
                    .map_err(BillRepositoryError::Database)?;

                Ok(CategorySpendingDto {
                    category,
                    total_amount: Money::from_cents(total_amount_cents),
                    bill_count: bill_count as u32,
                })
            })
            .collect::<Result<Vec<_>, _>>()
    }

    async fn find_by_bill_type(
        &self,
        bill_type_id: BillTypeId,
    ) -> Result<Vec<Bill>, BillRepositoryError> {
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
        .fetch_all(&self.pool)
        .await
        .map_err(BillRepositoryError::Database)?;

        let mut bills = Vec::with_capacity(rows.len());
        for row in rows {
            bills.push(self.row_to_bill(row).await?);
        }
        Ok(bills)
    }
}

impl SqlxBillRepository {
    async fn save_bill(
        &self,
        tx: &mut Transaction<'_, sqlx::Postgres>,
        bill: &Bill,
    ) -> Result<(), BillRepositoryError> {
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
        .execute(&mut **tx)
        .await
        .map_err(BillRepositoryError::Database)?;

        Ok(())
    }

    async fn save_item(
        &self,
        tx: &mut Transaction<'_, sqlx::Postgres>,
        item: &BillItem,
    ) -> Result<(), BillRepositoryError> {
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
        .execute(&mut **tx)
        .await
        .map_err(BillRepositoryError::Database)?;

        Ok(())
    }

    async fn save_split(
        &self,
        tx: &mut Transaction<'_, sqlx::Postgres>,
        split: &BillSplit,
    ) -> Result<(), BillRepositoryError> {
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
        .execute(&mut **tx)
        .await
        .map_err(BillRepositoryError::Database)?;

        Ok(())
    }

    async fn save_item_split(
        &self,
        tx: &mut Transaction<'_, sqlx::Postgres>,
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
        .execute(&mut **tx)
        .await
        .map_err(BillRepositoryError::Database)?;

        Ok(())
    }

    async fn find_items_by_bill(
        &self,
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
        .fetch_all(&self.pool)
        .await
        .map_err(BillRepositoryError::Database)?;

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            items.push(self.row_to_item(row).await?);
        }
        Ok(items)
    }

    async fn find_splits_by_bill(
        &self,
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
        .fetch_all(&self.pool)
        .await
        .map_err(BillRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| self.row_to_split(row))
            .collect::<Result<Vec<_>, _>>()
    }

    async fn row_to_bill(&self, row: sqlx::postgres::PgRow) -> Result<Bill, BillRepositoryError> {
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
        let category = category_str.parse::<BillCategory>().map_err(|_| {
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
        let status = status_str.parse::<BillStatus>().map_err(|_| {
            BillRepositoryError::Database(sqlx::Error::Decode("invalid status".into()))
        })?;
        let split_method_str: String = row
            .try_get("split_method")
            .map_err(BillRepositoryError::Database)?;
        let split_method = split_method_str.parse::<SplitMethod>().map_err(|_| {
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

        let blame: BlameInfo = serde_json::from_value(blame_json)
            .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        // Load items and splits
        let bill_id = BillId::from(id);
        let items = self.find_items_by_bill(bill_id).await?;
        let splits = self.find_splits_by_bill(bill_id).await?;

        Ok(Bill::reconstruct(
            bill_id,
            crate::modules::household::domain::value_objects::HouseholdId::from(household_id),
            bill_type_id.map(BillTypeId::from),
            name,
            category,
            Period::new(period_start, period_end).unwrap(),
            Money::from_cents(total_amount_cents),
            status,
            split_method,
            notes,
            MemberId::from(created_by),
            items,
            splits,
            created_at,
            confirmed_at,
            settled_at,
            blame,
        ))
    }

    async fn row_to_item(
        &self,
        row: sqlx::postgres::PgRow,
    ) -> Result<BillItem, BillRepositoryError> {
        let id: Uuid = row.try_get("id").map_err(BillRepositoryError::Database)?;
        let bill_id: Uuid = row
            .try_get("bill_id")
            .map_err(BillRepositoryError::Database)?;
        let description: String = row
            .try_get("description")
            .map_err(BillRepositoryError::Database)?;
        let quantity: Decimal = row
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

        let category = category_str.and_then(|c| c.parse::<ItemCategory>().ok());
        let split_method = split_method_str.parse::<SplitMethod>().map_err(|_| {
            BillRepositoryError::Database(sqlx::Error::Decode("invalid split_method".into()))
        })?;
        let blame: BlameInfo = serde_json::from_value(blame_json)
            .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        // Load item splits
        let item_splits = self.find_item_splits_by_item(BillItemId::from(id)).await?;

        Ok(BillItem::reconstruct(
            BillItemId::from(id),
            bill_id.into(),
            description,
            quantity,
            Money::from_cents(unit_price_cents),
            Money::from_cents(total_price_cents),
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

        let weight = Weight::from_basis_points(weight_bps as u32).map_err(|_| {
            BillRepositoryError::Database(sqlx::Error::Decode("invalid weight".into()))
        })?;
        let blame: BlameInfo = serde_json::from_value(blame_json)
            .map_err(|e| BillRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        Ok(BillSplit::reconstruct(
            BillSplitId::from(id),
            BillId::from(bill_id),
            MemberId::from(member_id),
            weight,
            Money::from_cents(amount_calculated_cents),
            is_custom,
            blame,
        ))
    }

    async fn find_item_splits_by_item(
        &self,
        item_id: crate::modules::billing::domain::value_objects::BillItemId,
    ) -> Result<Vec<BillItemSplit>, BillRepositoryError> {
        let rows = sqlx::query(
            r#"
            SELECT id, bill_item_id, member_id, weight_bps, amount_calculated_cents, is_custom
            FROM bill_item_splits
            WHERE bill_item_id = $1
            "#,
        )
        .bind(item_id)
        .fetch_all(&self.pool)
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

                let weight = Weight::from_basis_points(weight_bps as u32).map_err(|_| {
                    BillRepositoryError::Database(sqlx::Error::Decode("invalid weight".into()))
                })?;

                Ok(BillItemSplit::reconstruct(
                    BillItemSplitId::from(id),
                    BillItemId::from(bill_item_id),
                    MemberId::from(member_id),
                    weight,
                    Money::from_cents(amount_calculated_cents),
                    is_custom,
                ))
            })
            .collect::<Result<Vec<_>, _>>()
    }
}

#[async_trait]
impl BillTypeRepository for SqlxBillRepository {
    async fn save(&self, bill_type: &BillType) -> Result<(), BillRepositoryError> {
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
        .execute(&self.pool)
        .await
        .map_err(BillRepositoryError::Database)?;

        Ok(())
    }

    async fn find_by_id(&self, id: BillTypeId) -> Result<Option<BillType>, BillRepositoryError> {
        let row = sqlx::query(
            r#"
            SELECT id, household_id, name, category, default_split_method,
                   recurrence_json, default_items_json, is_active, created_at, updated_at
            FROM bill_types
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(BillRepositoryError::Database)?;

        match row {
            Some(row) => Ok(Some(self.row_to_bill_type(row)?)),
            None => Ok(None),
        }
    }

    async fn list_active(
        &self,
        household_id: HouseholdId,
    ) -> Result<Vec<BillType>, BillRepositoryError> {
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
        .fetch_all(&self.pool)
        .await
        .map_err(BillRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| self.row_to_bill_type(row))
            .collect::<Result<Vec<_>, _>>()
    }

    async fn find_by_category(
        &self,
        household_id: HouseholdId,
        category: BillCategory,
    ) -> Result<Vec<BillType>, BillRepositoryError> {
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
        .fetch_all(&self.pool)
        .await
        .map_err(BillRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| self.row_to_bill_type(row))
            .collect::<Result<Vec<_>, _>>()
    }
}

impl SqlxBillRepository {
    fn row_to_bill_type(
        &self,
        row: sqlx::postgres::PgRow,
    ) -> Result<BillType, BillRepositoryError> {
        let id: Uuid = row.try_get("id").map_err(BillRepositoryError::Database)?;
        let household_id: Uuid = row
            .try_get("household_id")
            .map_err(BillRepositoryError::Database)?;
        let name: String = row.try_get("name").map_err(BillRepositoryError::Database)?;
        let category_str: String = row
            .try_get("category")
            .map_err(BillRepositoryError::Database)?;
        let category = category_str.parse::<BillCategory>().map_err(|_| {
            BillRepositoryError::Database(sqlx::Error::Decode("invalid category".into()))
        })?;
        let default_split_method_str: String = row
            .try_get("default_split_method")
            .map_err(BillRepositoryError::Database)?;
        let default_split_method =
            default_split_method_str
                .parse::<SplitMethod>()
                .map_err(|_| {
                    BillRepositoryError::Database(sqlx::Error::Decode(
                        "invalid split_method".into(),
                    ))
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
            crate::modules::household::domain::value_objects::HouseholdId::from(household_id),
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
