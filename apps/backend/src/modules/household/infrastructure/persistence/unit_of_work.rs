use crate::modules::household::domain::aggregates::Household;
use crate::modules::household::domain::entities::Member;
use crate::modules::household::domain::repositories::HouseholdRepositoryError;
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId, Weight};
use crate::modules::identity::domain::value_objects::UserId;
use sqlx::{PgPool, Row, Transaction, types::uuid::Uuid};
use std::cell::UnsafeCell;
use time::OffsetDateTime;

/// Factory for creating UnitOfWork with transaction-bound repositories
pub struct HouseholdUnitOfWorkFactory {
    pool: PgPool,
}

impl HouseholdUnitOfWorkFactory {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Create a new UnitOfWork with transaction-bound repositories
    pub async fn begin(&self) -> Result<HouseholdUnitOfWork, sqlx::Error> {
        let tx = self.pool.begin().await?;
        Ok(HouseholdUnitOfWork {
            tx: UnsafeCell::new(Some(tx)),
        })
    }
}

/// Unit of Work with transaction-bound operations
/// Uses UnsafeCell for interior mutability since UnitOfWork guarantees single-threaded access
pub struct HouseholdUnitOfWork {
    tx: UnsafeCell<Option<Transaction<'static, sqlx::Postgres>>>,
}

impl HouseholdUnitOfWork {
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
}

#[async_trait::async_trait]
impl crate::modules::household::application::ports::UnitOfWork for HouseholdUnitOfWork {
    type HouseholdRepo = Self;
    type MemberRepo = Self;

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

// Implement HouseholdRepository for HouseholdUnitOfWork
#[async_trait::async_trait]
impl crate::modules::household::domain::repositories::HouseholdRepository for HouseholdUnitOfWork {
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

// Implement MemberRepository for HouseholdUnitOfWork
#[async_trait::async_trait]
impl crate::modules::household::domain::repositories::MemberRepository for HouseholdUnitOfWork {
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

// Safety: HouseholdUnitOfWork is only used within a single-threaded context (handlers hold &mut self)
unsafe impl Send for HouseholdUnitOfWork {}
unsafe impl Sync for HouseholdUnitOfWork {}
