use crate::modules::billing::domain::aggregates::{Bill, BillType};
use crate::modules::billing::domain::entities::{BillItem, BillSplit};
use crate::modules::billing::domain::value_objects::{
    BillCategory, BillId, BillStatus, BillTypeId,
};
use crate::modules::household::domain::value_objects::HouseholdId;
use crate::modules::household::domain::value_objects::{MemberId, Money, Period};
use crate::modules::identity::domain::UserId;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use time::Date;

#[derive(Debug, thiserror::Error)]
pub enum BillRepositoryError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("not found")]
    NotFound,
}

#[derive(Debug, Clone, Default)]
pub struct BillFilter {
    pub household_id: HouseholdId,
    pub bill_type_id: Option<BillTypeId>,
    pub category: Option<BillCategory>,
    pub status: Option<BillStatus>,
    pub period_start: Option<Date>,
    pub period_end: Option<Date>,
    pub created_by: Option<MemberId>,
    pub cursor: Option<BillId>,
    pub limit: u32,
}

pub struct BillWithRelations {
    pub bill: Bill,
    pub items: Vec<BillItem>,
    pub splits: Vec<BillSplit>,
}

#[async_trait]
pub trait BillRepository: Send + Sync {
    async fn save(&self, bill: &Bill) -> Result<(), BillRepositoryError>;
    async fn find_by_id(&self, id: BillId) -> Result<Option<Bill>, BillRepositoryError>;
    async fn find_by_id_with_relations(
        &self,
        id: BillId,
    ) -> Result<Option<BillWithRelations>, BillRepositoryError>;
    async fn list(&self, filter: BillFilter) -> Result<Vec<Bill>, BillRepositoryError>;
    async fn get_monthly_balances(
        &self,
        household_id: HouseholdId,
        month: Date,
    ) -> Result<Vec<UserBalanceDto>, BillRepositoryError>;
    async fn get_spending_by_category(
        &self,
        household_id: HouseholdId,
        period: Period,
    ) -> Result<Vec<CategorySpendingDto>, BillRepositoryError>;
    async fn find_by_bill_type(
        &self,
        bill_type_id: BillTypeId,
    ) -> Result<Vec<Bill>, BillRepositoryError>;
}

#[async_trait]
pub trait BillTypeRepository: Send + Sync {
    async fn save(&self, bill_type: &BillType) -> Result<(), BillRepositoryError>;
    async fn find_by_id(&self, id: BillTypeId) -> Result<Option<BillType>, BillRepositoryError>;
    async fn list_active(
        &self,
        household_id: HouseholdId,
    ) -> Result<Vec<BillType>, BillRepositoryError>;
    async fn find_by_category(
        &self,
        household_id: HouseholdId,
        category: BillCategory,
    ) -> Result<Vec<BillType>, BillRepositoryError>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserBalanceDto {
    pub user_id: UserId,
    pub member_id: MemberId,
    pub name: String,
    pub total_owed: Money,
    pub total_paid: Money,
    pub balance: Money, // positive = owes, negative = is owed
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategorySpendingDto {
    pub category: BillCategory,
    pub total_amount: Money,
    pub bill_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyBalanceDto {
    pub user_id: UserId,
    pub member_id: MemberId,
    pub name: String,
    pub total_owed: Money,
    pub total_paid: Money,
    pub balance: Money,
}

// Blanket impl for Arc<T>
#[async_trait]
impl<T: BillRepository + ?Sized> BillRepository for Arc<T> {
    async fn save(&self, bill: &Bill) -> Result<(), BillRepositoryError> {
        (**self).save(bill).await
    }
    async fn find_by_id(&self, id: BillId) -> Result<Option<Bill>, BillRepositoryError> {
        (**self).find_by_id(id).await
    }
    async fn find_by_id_with_relations(
        &self,
        id: BillId,
    ) -> Result<Option<BillWithRelations>, BillRepositoryError> {
        (**self).find_by_id_with_relations(id).await
    }
    async fn list(&self, filter: BillFilter) -> Result<Vec<Bill>, BillRepositoryError> {
        (**self).list(filter).await
    }
    async fn get_monthly_balances(
        &self,
        household_id: HouseholdId,
        month: Date,
    ) -> Result<Vec<UserBalanceDto>, BillRepositoryError> {
        (**self).get_monthly_balances(household_id, month).await
    }
    async fn get_spending_by_category(
        &self,
        household_id: HouseholdId,
        period: Period,
    ) -> Result<Vec<CategorySpendingDto>, BillRepositoryError> {
        (**self)
            .get_spending_by_category(household_id, period)
            .await
    }
    async fn find_by_bill_type(
        &self,
        bill_type_id: BillTypeId,
    ) -> Result<Vec<Bill>, BillRepositoryError> {
        (**self).find_by_bill_type(bill_type_id).await
    }
}

#[async_trait]
impl<T: BillTypeRepository + ?Sized> BillTypeRepository for Arc<T> {
    async fn save(&self, bill_type: &BillType) -> Result<(), BillRepositoryError> {
        (**self).save(bill_type).await
    }
    async fn find_by_id(&self, id: BillTypeId) -> Result<Option<BillType>, BillRepositoryError> {
        (**self).find_by_id(id).await
    }
    async fn list_active(
        &self,
        household_id: HouseholdId,
    ) -> Result<Vec<BillType>, BillRepositoryError> {
        (**self).list_active(household_id).await
    }
    async fn find_by_category(
        &self,
        household_id: HouseholdId,
        category: BillCategory,
    ) -> Result<Vec<BillType>, BillRepositoryError> {
        (**self).find_by_category(household_id, category).await
    }
}
