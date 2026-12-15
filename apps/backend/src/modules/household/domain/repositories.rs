use crate::modules::household::domain::aggregates::Household;
use crate::modules::household::domain::entities::Member;
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId};
use crate::modules::identity::domain::value_objects::UserId;
use async_trait::async_trait;
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum HouseholdRepositoryError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("not found")]
    NotFound,
}

#[async_trait]
pub trait HouseholdRepository: Send + Sync {
    async fn save(&self, household: &Household) -> Result<(), HouseholdRepositoryError>;
    async fn find_by_id(
        &self,
        id: &HouseholdId,
    ) -> Result<Option<Household>, HouseholdRepositoryError>;
    async fn find_by_user_id(
        &self,
        user_id: &UserId,
    ) -> Result<Option<Household>, HouseholdRepositoryError>;
    async fn find_all(&self) -> Result<Vec<Household>, HouseholdRepositoryError>;
}

#[async_trait]
pub trait MemberRepository: Send + Sync {
    async fn save(&self, member: &Member) -> Result<(), HouseholdRepositoryError>;
    async fn find_by_id(&self, id: &MemberId) -> Result<Option<Member>, HouseholdRepositoryError>;
    async fn find_by_household(
        &self,
        household_id: &HouseholdId,
    ) -> Result<Vec<Member>, HouseholdRepositoryError>;
    async fn find_by_user_id(
        &self,
        user_id: &UserId,
    ) -> Result<Option<Member>, HouseholdRepositoryError>;
}

// Blanket impl for Arc<T>
#[async_trait]
impl<T: HouseholdRepository + ?Sized> HouseholdRepository for Arc<T> {
    async fn save(&self, household: &Household) -> Result<(), HouseholdRepositoryError> {
        (**self).save(household).await
    }
    async fn find_by_id(
        &self,
        id: &HouseholdId,
    ) -> Result<Option<Household>, HouseholdRepositoryError> {
        (**self).find_by_id(id).await
    }
    async fn find_by_user_id(
        &self,
        user_id: &UserId,
    ) -> Result<Option<Household>, HouseholdRepositoryError> {
        (**self).find_by_user_id(user_id).await
    }
    async fn find_all(&self) -> Result<Vec<Household>, HouseholdRepositoryError> {
        (**self).find_all().await
    }
}

#[async_trait]
impl<T: MemberRepository + ?Sized> MemberRepository for Arc<T> {
    async fn save(&self, member: &Member) -> Result<(), HouseholdRepositoryError> {
        (**self).save(member).await
    }
    async fn find_by_id(&self, id: &MemberId) -> Result<Option<Member>, HouseholdRepositoryError> {
        (**self).find_by_id(id).await
    }
    async fn find_by_household(
        &self,
        household_id: &HouseholdId,
    ) -> Result<Vec<Member>, HouseholdRepositoryError> {
        (**self).find_by_household(household_id).await
    }
    async fn find_by_user_id(
        &self,
        user_id: &UserId,
    ) -> Result<Option<Member>, HouseholdRepositoryError> {
        (**self).find_by_user_id(user_id).await
    }
}
