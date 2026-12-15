use crate::modules::household::application::ports::{HouseholdRepository, MemberRepository};
use crate::modules::household::domain::aggregates::Household;
use crate::modules::household::domain::entities::Member;
use crate::modules::household::domain::repositories::HouseholdRepositoryError;
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId, Weight};
use crate::modules::identity::domain::value_objects::UserId;
use async_trait::async_trait;
use sqlx::{PgPool, Row, types::uuid::Uuid};
use std::str::FromStr;
use time::OffsetDateTime;

pub struct SqlxHouseholdRepository {
    pool: PgPool,
}

impl SqlxHouseholdRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl HouseholdRepository for SqlxHouseholdRepository {
    async fn save(&self, household: &Household) -> Result<(), HouseholdRepositoryError> {
        let id = Uuid::parse_str(&household.id().to_string()).unwrap();
        let created_by = Uuid::parse_str(&household.created_by().to_string()).unwrap();

        sqlx::query(
            r#"
            INSERT INTO households (id, name, created_by, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(id)
        .bind(household.name())
        .bind(created_by)
        .bind(household.created_at())
        .bind(household.updated_at())
        .execute(&self.pool)
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        // Save members
        for member in household.members().values() {
            self.save_member(member).await?;
        }

        Ok(())
    }

    async fn find_by_id(
        &self,
        id: &HouseholdId,
    ) -> Result<Option<Household>, HouseholdRepositoryError> {
        let uuid = Uuid::parse_str(&id.to_string()).unwrap();

        let row = sqlx::query(
            r#"
            SELECT id, name, created_by, created_at, updated_at
            FROM households
            WHERE id = $1
            "#,
        )
        .bind(uuid)
        .fetch_optional(&self.pool)
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        let household_row = match row {
            Some(row) => row,
            None => return Ok(None),
        };

        let household_id =
            HouseholdId::from_str(&household_row.try_get::<Uuid, _>("id").unwrap().to_string())
                .unwrap();
        let name: String = household_row.try_get("name").unwrap();
        let created_by_uuid: Uuid = household_row.try_get("created_by").unwrap();
        let created_by = UserId::from_str(&created_by_uuid.to_string()).unwrap();
        let created_at: OffsetDateTime = household_row.try_get("created_at").unwrap();
        let updated_at: OffsetDateTime = household_row.try_get("updated_at").unwrap();

        // Load members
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

    async fn find_by_user_id(
        &self,
        user_id: &UserId,
    ) -> Result<Option<Household>, HouseholdRepositoryError> {
        let uuid = Uuid::parse_str(&user_id.to_string()).unwrap();

        // Find household through member
        let row = sqlx::query(
            r#"
            SELECT h.id, h.name, h.created_by, h.created_at, h.updated_at
            FROM households h
            JOIN members m ON h.id = m.household_id
            WHERE m.user_id = $1 AND m.left_at IS NULL
            "#,
        )
        .bind(uuid)
        .fetch_optional(&self.pool)
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        let household_row = match row {
            Some(row) => row,
            None => return Ok(None),
        };

        let household_id =
            HouseholdId::from_str(&household_row.try_get::<Uuid, _>("id").unwrap().to_string())
                .unwrap();
        HouseholdRepository::find_by_id(self, &household_id).await
    }

    async fn find_all(&self) -> Result<Vec<Household>, HouseholdRepositoryError> {
        // Single query with JOIN to avoid N+1
        let rows = sqlx::query(
            r#"
            SELECT 
                h.id as household_id,
                h.name as household_name,
                h.created_by,
                h.created_at,
                h.updated_at,
                m.id as member_id,
                m.household_id as member_household_id,
                m.user_id,
                m.name as member_name,
                m.weight_bps,
                m.is_admin,
                m.joined_at,
                m.left_at
            FROM households h
            LEFT JOIN members m ON h.id = m.household_id
            ORDER BY h.created_at DESC, m.joined_at
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        // Group members by household in memory
        use std::collections::HashMap;
        let mut household_map: HashMap<
            HouseholdId,
            (String, UserId, OffsetDateTime, OffsetDateTime, Vec<Member>),
        > = HashMap::new();

        for row in rows {
            let household_id: Uuid = row
                .try_get("household_id")
                .map_err(HouseholdRepositoryError::Database)?;
            let household_id = HouseholdId::from_str(&household_id.to_string()).unwrap();
            let name: String = row
                .try_get("household_name")
                .map_err(HouseholdRepositoryError::Database)?;
            let created_by_uuid: Uuid = row
                .try_get("created_by")
                .map_err(HouseholdRepositoryError::Database)?;
            let created_by = UserId::from_str(&created_by_uuid.to_string()).unwrap();
            let created_at: OffsetDateTime = row
                .try_get("created_at")
                .map_err(HouseholdRepositoryError::Database)?;
            let updated_at: OffsetDateTime = row
                .try_get("updated_at")
                .map_err(HouseholdRepositoryError::Database)?;

            let entry = household_map
                .entry(household_id)
                .or_insert_with(|| (name, created_by, created_at, updated_at, Vec::new()));

            // Add member if present (LEFT JOIN can return NULL members)
            let member_id_opt: Option<Uuid> = row.try_get("member_id").ok();
            if let Some(_member_uuid) = member_id_opt {
                let member = self.row_to_member_from_join(row)?;
                entry.4.push(member);
            }
        }

        let households = household_map
            .into_iter()
            .map(
                |(id, (name, created_by, created_at, updated_at, members))| {
                    Household::reconstruct(id, name, created_by, members, created_at, updated_at)
                },
            )
            .collect();

        Ok(households)
    }
}

impl SqlxHouseholdRepository {
    async fn save_member(&self, member: &Member) -> Result<(), HouseholdRepositoryError> {
        let id = Uuid::parse_str(&member.id().to_string()).unwrap();
        let household_id = Uuid::parse_str(&member.household_id().to_string()).unwrap();
        let user_id = Uuid::parse_str(&member.user_id().to_string()).unwrap();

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
        .bind(id)
        .bind(household_id)
        .bind(user_id)
        .bind(member.name())
        .bind(member.weight_default().basis_points() as i32)
        .bind(member.is_admin())
        .bind(member.joined_at())
        .bind(member.left_at())
        .execute(&self.pool)
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        Ok(())
    }

    async fn find_members_by_household(
        &self,
        household_id: &HouseholdId,
    ) -> Result<Vec<Member>, HouseholdRepositoryError> {
        let uuid = Uuid::parse_str(&household_id.to_string()).unwrap();

        let rows = sqlx::query(
            r#"
            SELECT id, household_id, user_id, name, weight_bps, is_admin, joined_at, left_at
            FROM members
            WHERE household_id = $1
            ORDER BY joined_at
            "#,
        )
        .bind(uuid)
        .fetch_all(&self.pool)
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| self.row_to_member(row))
            .collect::<Result<Vec<_>, _>>()
    }

    fn row_to_member(
        &self,
        row: sqlx::postgres::PgRow,
    ) -> Result<Member, HouseholdRepositoryError> {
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

        let member_id = MemberId::from_str(&id.to_string()).map_err(|_| {
            HouseholdRepositoryError::Database(sqlx::Error::Decode("invalid member_id".into()))
        })?;
        let user_id = UserId::from_str(&user_id.to_string()).map_err(|_| {
            HouseholdRepositoryError::Database(sqlx::Error::Decode("invalid user_id".into()))
        })?;
        let weight = Weight::from_basis_points(weight_bps as u32).map_err(|_| {
            HouseholdRepositoryError::Database(sqlx::Error::Decode("invalid weight".into()))
        })?;

        Ok(Member::reconstruct(
            member_id,
            household_id,
            user_id,
            name,
            weight,
            is_admin,
            joined_at,
            left_at,
        ))
    }

    fn row_to_member_from_join(
        &self,
        row: sqlx::postgres::PgRow,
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

        let member_id = MemberId::from_str(&id.to_string()).map_err(|_| {
            HouseholdRepositoryError::Database(sqlx::Error::Decode("invalid member_id".into()))
        })?;
        let user_id = UserId::from_str(&user_id.to_string()).map_err(|_| {
            HouseholdRepositoryError::Database(sqlx::Error::Decode("invalid user_id".into()))
        })?;
        let weight = Weight::from_basis_points(weight_bps as u32).map_err(|_| {
            HouseholdRepositoryError::Database(sqlx::Error::Decode("invalid weight".into()))
        })?;

        Ok(Member::reconstruct(
            member_id,
            household_id,
            user_id,
            name,
            weight,
            is_admin,
            joined_at,
            left_at,
        ))
    }
}

#[async_trait]
impl MemberRepository for SqlxHouseholdRepository {
    async fn save(&self, member: &Member) -> Result<(), HouseholdRepositoryError> {
        self.save_member(member).await
    }

    async fn find_by_id(&self, id: &MemberId) -> Result<Option<Member>, HouseholdRepositoryError> {
        let uuid = Uuid::parse_str(&id.to_string()).unwrap();

        let row = sqlx::query(
            r#"
            SELECT id, household_id, user_id, name, weight_bps, is_admin, joined_at, left_at
            FROM members
            WHERE id = $1
            "#,
        )
        .bind(uuid)
        .fetch_optional(&self.pool)
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        match row {
            Some(row) => Ok(Some(self.row_to_member(row)?)),
            None => Ok(None),
        }
    }

    async fn find_by_household(
        &self,
        household_id: &HouseholdId,
    ) -> Result<Vec<Member>, HouseholdRepositoryError> {
        self.find_members_by_household(household_id).await
    }

    async fn find_by_user_id(
        &self,
        user_id: &UserId,
    ) -> Result<Option<Member>, HouseholdRepositoryError> {
        let uuid = Uuid::parse_str(&user_id.to_string()).unwrap();

        let row = sqlx::query(
            r#"
            SELECT id, household_id, user_id, name, weight_bps, is_admin, joined_at, left_at
            FROM members
            WHERE user_id = $1 AND left_at IS NULL
            "#,
        )
        .bind(uuid)
        .fetch_optional(&self.pool)
        .await
        .map_err(HouseholdRepositoryError::Database)?;

        match row {
            Some(row) => Ok(Some(self.row_to_member(row)?)),
            None => Ok(None),
        }
    }
}

pub mod unit_of_work;
pub use unit_of_work::{HouseholdUnitOfWork, HouseholdUnitOfWorkFactory};
