use crate::modules::household::domain::value_objects::{MemberId, Weight};
use crate::modules::household::domain::errors::HouseholdError;
use crate::modules::identity::domain::value_objects::UserId;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member {
    id: MemberId,
    household_id: Uuid, // HouseholdId but using Uuid for cross-module reference
    user_id: UserId,
    name: String,
    weight_default: Weight,        // Default weight for proportional splits
    is_admin: bool,
    joined_at: OffsetDateTime,
    left_at: Option<OffsetDateTime>,
}

impl Member {
    pub fn new(
        household_id: Uuid,
        user_id: UserId,
        name: String,
        weight_default: Weight,
        is_admin: bool,
    ) -> Result<Self, HouseholdError> {
        if name.trim().is_empty() {
            return Err(HouseholdError::EmptyName);
        }

        Ok(Member {
            id: MemberId::default(),
            household_id,
            user_id,
            name: name.trim().to_string(),
            weight_default,
            is_admin,
            joined_at: OffsetDateTime::now_utc(),
            left_at: None,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstruct(
        id: MemberId,
        household_id: Uuid,
        user_id: UserId,
        name: String,
        weight_default: Weight,
        is_admin: bool,
        joined_at: OffsetDateTime,
        left_at: Option<OffsetDateTime>,
    ) -> Self {
        Member {
            id,
            household_id,
            user_id,
            name,
            weight_default,
            is_admin,
            joined_at,
            left_at,
        }
    }

    pub fn id(&self) -> MemberId {
        self.id
    }

    pub fn household_id(&self) -> Uuid {
        self.household_id
    }

    pub fn user_id(&self) -> UserId {
        self.user_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn weight_default(&self) -> Weight {
        self.weight_default
    }

    pub fn is_admin(&self) -> bool {
        self.is_admin
    }

    pub fn joined_at(&self) -> OffsetDateTime {
        self.joined_at
    }

    pub fn left_at(&self) -> Option<OffsetDateTime> {
        self.left_at
    }

    pub fn is_active(&self) -> bool {
        self.left_at.is_none()
    }

    pub fn update_weight(&mut self, weight: Weight) {
        self.weight_default = weight;
    }

    pub fn set_admin(&mut self, is_admin: bool) {
        self.is_admin = is_admin;
    }

    pub fn leave(&mut self) {
        self.left_at = Some(OffsetDateTime::now_utc());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::household::domain::value_objects::Weight;

    #[test]
    fn member_creation() {
        let member = Member::new(
            Uuid::now_v7(),
            UserId::default(),
            "João".to_string(),
            Weight::from_basis_points(5000).unwrap(),
            true,
        ).unwrap();
        
        assert_eq!(member.name(), "João");
        assert!(member.is_admin());
        assert!(member.is_active());
        assert_eq!(member.weight_default().basis_points(), 5000);
    }

    #[test]
    fn member_empty_name_fails() {
        let result = Member::new(
            Uuid::now_v7(),
            UserId::default(),
            "".to_string(),
            Weight::from_basis_points(5000).unwrap(),
            false,
        );
        assert!(matches!(result, Err(HouseholdError::EmptyName)));
    }
}