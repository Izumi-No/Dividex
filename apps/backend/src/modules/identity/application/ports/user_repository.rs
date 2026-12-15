use crate::modules::identity::domain::{Email, RefreshSession, SessionId, User, UserId};
use async_trait::async_trait;
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum UserRepositoryError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("user not found")]
    NotFound,
}

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn save(&self, user: &User) -> Result<(), UserRepositoryError>;
    async fn find_by_id(&self, id: &UserId) -> Result<Option<User>, UserRepositoryError>;
    async fn find_by_email(&self, email: &Email) -> Result<Option<User>, UserRepositoryError>;
    async fn find_all(&self) -> Result<Vec<User>, UserRepositoryError>;
    async fn delete(&self, id: &UserId) -> Result<(), UserRepositoryError>;
    async fn count_active_admins(&self) -> Result<usize, UserRepositoryError>;
}

#[async_trait]
pub trait SessionRepository: Send + Sync {
    async fn save(&self, session: &RefreshSession) -> Result<(), UserRepositoryError>;
    async fn find_by_id(
        &self,
        id: &SessionId,
    ) -> Result<Option<RefreshSession>, UserRepositoryError>;
    async fn find_active_by_user_id(
        &self,
        user_id: &UserId,
    ) -> Result<Vec<RefreshSession>, UserRepositoryError>;
    async fn revoke_all_for_user(&self, user_id: &UserId) -> Result<(), UserRepositoryError>;
}

/// Transaction-aware repositories for atomic multi-operation workflows
#[async_trait]
pub trait TransactionalUserRepository: UserRepository {
    /// Create a repository instance bound to an existing transaction
    /// The transaction has 'static lifetime (from pool), reference has 'a lifetime
    fn with_transaction<'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'static, sqlx::Postgres>,
    ) -> Box<dyn UserRepository + 'a>;
}

#[async_trait]
pub trait TransactionalSessionRepository: SessionRepository {
    fn with_transaction<'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'static, sqlx::Postgres>,
    ) -> Box<dyn SessionRepository + 'a>;
}

// Blanket impl for Arc<T>
#[async_trait]
impl<T: UserRepository + ?Sized> UserRepository for Arc<T> {
    async fn save(&self, user: &User) -> Result<(), UserRepositoryError> {
        (**self).save(user).await
    }
    async fn find_by_id(&self, id: &UserId) -> Result<Option<User>, UserRepositoryError> {
        (**self).find_by_id(id).await
    }
    async fn find_by_email(&self, email: &Email) -> Result<Option<User>, UserRepositoryError> {
        (**self).find_by_email(email).await
    }
    async fn find_all(&self) -> Result<Vec<User>, UserRepositoryError> {
        (**self).find_all().await
    }
    async fn delete(&self, id: &UserId) -> Result<(), UserRepositoryError> {
        (**self).delete(id).await
    }
    async fn count_active_admins(&self) -> Result<usize, UserRepositoryError> {
        (**self).count_active_admins().await
    }
}

#[async_trait]
impl<T: SessionRepository + ?Sized> SessionRepository for Arc<T> {
    async fn save(&self, session: &RefreshSession) -> Result<(), UserRepositoryError> {
        (**self).save(session).await
    }
    async fn find_by_id(
        &self,
        id: &SessionId,
    ) -> Result<Option<RefreshSession>, UserRepositoryError> {
        (**self).find_by_id(id).await
    }
    async fn find_active_by_user_id(
        &self,
        user_id: &UserId,
    ) -> Result<Vec<RefreshSession>, UserRepositoryError> {
        (**self).find_active_by_user_id(user_id).await
    }
    async fn revoke_all_for_user(&self, user_id: &UserId) -> Result<(), UserRepositoryError> {
        (**self).revoke_all_for_user(user_id).await
    }
}

// Transactional blanket impls for Arc
#[async_trait]
impl<T: TransactionalUserRepository + ?Sized> TransactionalUserRepository for Arc<T> {
    fn with_transaction<'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'static, sqlx::Postgres>,
    ) -> Box<dyn UserRepository + 'a> {
        (**self).with_transaction(tx)
    }
}

#[async_trait]
impl<T: TransactionalSessionRepository + ?Sized> TransactionalSessionRepository for Arc<T> {
    fn with_transaction<'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'static, sqlx::Postgres>,
    ) -> Box<dyn SessionRepository + 'a> {
        (**self).with_transaction(tx)
    }
}
