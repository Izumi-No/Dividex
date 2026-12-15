use crate::modules::identity::application::ports::user_repository::{
    SessionRepository, UserRepository, UserRepositoryError,
};
use crate::modules::identity::domain::{
    Email, PasswordHash, RefreshSession, RefreshTokenHash, Role, SessionId, User, UserId,
};
use async_trait::async_trait;
use sqlx::{PgPool, Row, types::uuid::Uuid};
use std::str::FromStr;
use time::OffsetDateTime;

pub struct SqlxUserRepository {
    pool: PgPool,
}

impl SqlxUserRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl UserRepository for SqlxUserRepository {
    async fn save(&self, user: &User) -> Result<(), UserRepositoryError> {
        let email: &str = user.email().as_ref();
        let password_hash: &str = user.password_hash().as_ref();
        let role: &str = user.role().into();
        let id = Uuid::parse_str(&user.id().to_string()).unwrap();

        sqlx::query(
            r#"
            INSERT INTO users (id, email, password_hash, role, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (id) DO UPDATE SET
                email = EXCLUDED.email,
                password_hash = EXCLUDED.password_hash,
                role = EXCLUDED.role,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(id)
        .bind(email)
        .bind(password_hash)
        .bind(role)
        .bind(user.created_at())
        .bind(user.updated_at())
        .execute(&self.pool)
        .await
        .map_err(UserRepositoryError::Database)?;

        Ok(())
    }

    async fn find_by_id(&self, id: &UserId) -> Result<Option<User>, UserRepositoryError> {
        let uuid = Uuid::parse_str(&id.to_string()).unwrap();
        let row = sqlx::query(
            r#"
            SELECT id, email, password_hash, role, created_at, updated_at
            FROM users
            WHERE id = $1
            "#,
        )
        .bind(uuid)
        .fetch_optional(&self.pool)
        .await
        .map_err(UserRepositoryError::Database)?;

        match row {
            Some(row) => Ok(Some(self.row_to_user(row)?)),
            None => Ok(None),
        }
    }

    async fn find_by_email(&self, email: &Email) -> Result<Option<User>, UserRepositoryError> {
        let row = sqlx::query(
            r#"
            SELECT id, email, password_hash, role, created_at, updated_at
            FROM users
            WHERE email = $1
            "#,
        )
        .bind(email.as_ref())
        .fetch_optional(&self.pool)
        .await
        .map_err(UserRepositoryError::Database)?;

        match row {
            Some(row) => Ok(Some(self.row_to_user(row)?)),
            None => Ok(None),
        }
    }

    async fn find_all(&self) -> Result<Vec<User>, UserRepositoryError> {
        let rows = sqlx::query(
            r#"
            SELECT id, email, password_hash, role, created_at, updated_at
            FROM users
            ORDER BY created_at DESC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(UserRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| self.row_to_user(row))
            .collect::<Result<Vec<_>, _>>()
    }

    async fn delete(&self, id: &UserId) -> Result<(), UserRepositoryError> {
        let uuid = Uuid::parse_str(&id.to_string()).unwrap();
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(uuid)
            .execute(&self.pool)
            .await
            .map_err(UserRepositoryError::Database)?;

        Ok(())
    }

    async fn count_active_admins(&self) -> Result<usize, UserRepositoryError> {
        let count: i64 = sqlx::query_scalar(r#"SELECT COUNT(*) FROM users WHERE role = 'admin'"#)
            .fetch_one(&self.pool)
            .await
            .map_err(UserRepositoryError::Database)?;

        Ok(count as usize)
    }
}

impl SqlxUserRepository {
    fn row_to_user(&self, row: sqlx::postgres::PgRow) -> Result<User, UserRepositoryError> {
        let id: Uuid = row.try_get("id").map_err(UserRepositoryError::Database)?;
        let email_str: String = row
            .try_get("email")
            .map_err(UserRepositoryError::Database)?;
        let password_hash_str: String = row
            .try_get("password_hash")
            .map_err(UserRepositoryError::Database)?;
        let role_str: String = row.try_get("role").map_err(UserRepositoryError::Database)?;
        let created_at: OffsetDateTime = row
            .try_get("created_at")
            .map_err(UserRepositoryError::Database)?;
        let updated_at: OffsetDateTime = row
            .try_get("updated_at")
            .map_err(UserRepositoryError::Database)?;

        let id = UserId::from_str(&id.to_string()).map_err(|_| {
            UserRepositoryError::Database(sqlx::Error::Decode("invalid user_id".into()))
        })?;
        let email = Email::try_from(email_str.as_str()).map_err(|_| {
            UserRepositoryError::Database(sqlx::Error::Decode("invalid email".into()))
        })?;
        let password_hash = PasswordHash::from(password_hash_str);
        let role = Role::from_str(&role_str)
            .map_err(|e| UserRepositoryError::Database(sqlx::Error::Decode(e.into())))?;

        Ok(User::rehydrate(
            id,
            email,
            role,
            password_hash,
            created_at,
            updated_at,
        ))
    }
}

pub struct SqlxSessionRepository {
    pool: PgPool,
}

impl SqlxSessionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SessionRepository for SqlxSessionRepository {
    async fn save(&self, session: &RefreshSession) -> Result<(), UserRepositoryError> {
        let revoked_at = session.revoked_at();
        let id = Uuid::parse_str(&session.id().to_string()).unwrap();
        let user_id = Uuid::parse_str(&session.user_id().to_string()).unwrap();

        sqlx::query(
            r#"
            INSERT INTO refresh_sessions (id, user_id, token_hash, expires_at, revoked_at, created_at)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (id) DO UPDATE SET
                revoked_at = EXCLUDED.revoked_at
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(session.token_hash().as_ref())
        .bind(session.expires_at())
        .bind(revoked_at)
        .bind(session.created_at())
        .execute(&self.pool)
        .await
        .map_err(UserRepositoryError::Database)?;

        Ok(())
    }

    async fn find_by_id(
        &self,
        id: &SessionId,
    ) -> Result<Option<RefreshSession>, UserRepositoryError> {
        let uuid = Uuid::parse_str(&id.to_string()).unwrap();
        let row = sqlx::query(
            r#"
            SELECT id, user_id, token_hash, expires_at, revoked_at, created_at
            FROM refresh_sessions
            WHERE id = $1
            "#,
        )
        .bind(uuid)
        .fetch_optional(&self.pool)
        .await
        .map_err(UserRepositoryError::Database)?;

        match row {
            Some(row) => Ok(Some(self.row_to_session(row)?)),
            None => Ok(None),
        }
    }

    async fn find_active_by_user_id(
        &self,
        user_id: &UserId,
    ) -> Result<Vec<RefreshSession>, UserRepositoryError> {
        let now = OffsetDateTime::now_utc();
        let uuid = Uuid::parse_str(&user_id.to_string()).unwrap();
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, token_hash, expires_at, revoked_at, created_at
            FROM refresh_sessions
            WHERE user_id = $1 AND expires_at > $2 AND revoked_at IS NULL
            ORDER BY created_at DESC
            "#,
        )
        .bind(uuid)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(UserRepositoryError::Database)?;

        rows.into_iter()
            .map(|row| self.row_to_session(row))
            .collect::<Result<Vec<_>, _>>()
    }

    async fn revoke_all_for_user(&self, user_id: &UserId) -> Result<(), UserRepositoryError> {
        let now = OffsetDateTime::now_utc();
        let uuid = Uuid::parse_str(&user_id.to_string()).unwrap();

        sqlx::query(
            r#"
            UPDATE refresh_sessions
            SET revoked_at = $1
            WHERE user_id = $2 AND revoked_at IS NULL
            "#,
        )
        .bind(now)
        .bind(uuid)
        .execute(&self.pool)
        .await
        .map_err(UserRepositoryError::Database)?;

        Ok(())
    }
}

impl SqlxSessionRepository {
    fn row_to_session(
        &self,
        row: sqlx::postgres::PgRow,
    ) -> Result<RefreshSession, UserRepositoryError> {
        let id: Uuid = row.try_get("id").map_err(UserRepositoryError::Database)?;
        let user_id: Uuid = row
            .try_get("user_id")
            .map_err(UserRepositoryError::Database)?;
        let token_hash_str: String = row
            .try_get("token_hash")
            .map_err(UserRepositoryError::Database)?;
        let expires_at: OffsetDateTime = row
            .try_get("expires_at")
            .map_err(UserRepositoryError::Database)?;
        let revoked_at: Option<OffsetDateTime> = row
            .try_get("revoked_at")
            .map_err(UserRepositoryError::Database)?;
        let created_at: OffsetDateTime = row
            .try_get("created_at")
            .map_err(UserRepositoryError::Database)?;

        let id = SessionId::from_str(&id.to_string()).map_err(|_| {
            UserRepositoryError::Database(sqlx::Error::Decode("invalid session_id".into()))
        })?;
        let user_id = UserId::from_str(&user_id.to_string()).map_err(|_| {
            UserRepositoryError::Database(sqlx::Error::Decode("invalid user_id".into()))
        })?;
        let token_hash = RefreshTokenHash::from(token_hash_str);

        Ok(RefreshSession::rehydrate(
            id, user_id, token_hash, expires_at, revoked_at, created_at,
        ))
    }
}
