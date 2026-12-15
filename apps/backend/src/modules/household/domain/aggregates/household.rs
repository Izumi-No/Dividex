use crate::modules::household::domain::entities::Member;
use crate::modules::household::domain::errors::HouseholdError;
use crate::modules::household::domain::events::DomainEvent;
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId, Weight};
use crate::modules::identity::domain::value_objects::UserId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use time::OffsetDateTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Household {
    id: HouseholdId,
    name: String,
    created_by: UserId,
    members: HashMap<MemberId, Member>,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    #[serde(skip)]
    events: Vec<DomainEvent>,
}

impl Household {
    /// Factory: creates a new household with the creator as admin member
    pub fn create(name: String, created_by: UserId) -> Result<Self, HouseholdError> {
        if name.trim().is_empty() {
            return Err(HouseholdError::EmptyName);
        }

        let household_id = HouseholdId::default();
        let member = Member::new(
            household_id.into(),
            created_by,
            "Owner".to_string(),
            Weight::from_basis_points(10_000).unwrap(), // 100% weight for single member
            true,                                       // admin
        )?;

        let mut members = HashMap::new();
        members.insert(member.id(), member);

        let mut household = Household {
            id: household_id,
            name: name.trim().to_string(),
            created_by,
            members,
            created_at: OffsetDateTime::now_utc(),
            updated_at: OffsetDateTime::now_utc(),
            events: vec![],
        };

        household.add_event(DomainEvent::HouseholdCreated {
            household_id: household.id,
            name: household.name.clone(),
            created_by,
            occurred_at: household.created_at,
        });

        Ok(household)
    }

    /// Factory: reconstructs from database (no events emitted)
    pub fn reconstruct(
        id: HouseholdId,
        name: String,
        created_by: UserId,
        members: Vec<Member>,
        created_at: OffsetDateTime,
        updated_at: OffsetDateTime,
    ) -> Self {
        let members_map: HashMap<_, _> = members.into_iter().map(|m| (m.id(), m)).collect();
        Household {
            id,
            name,
            created_by,
            members: members_map,
            created_at,
            updated_at,
            events: vec![],
        }
    }

    pub fn id(&self) -> HouseholdId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn created_by(&self) -> UserId {
        self.created_by
    }

    pub fn members(&self) -> &HashMap<MemberId, Member> {
        &self.members
    }

    /// Active members ordered by join time (stable iteration for split calculations).
    pub fn active_members(&self) -> Vec<&Member> {
        let mut members: Vec<&Member> = self.members.values().filter(|m| m.is_active()).collect();
        members.sort_by(|a, b| {
            a.joined_at()
                .cmp(&b.joined_at())
                .then_with(|| a.id().to_string().cmp(&b.id().to_string()))
        });
        members
    }

    /// Active admin members ordered by join time.
    pub fn admin_members(&self) -> Vec<&Member> {
        let mut members: Vec<&Member> = self
            .members
            .values()
            .filter(|m| m.is_active() && m.is_admin())
            .collect();
        members.sort_by(|a, b| {
            a.joined_at()
                .cmp(&b.joined_at())
                .then_with(|| a.id().to_string().cmp(&b.id().to_string()))
        });
        members
    }

    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    pub fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }

    /// Adds a new member to the household
    pub fn add_member(
        &mut self,
        user_id: UserId,
        name: String,
        weight: Weight,
        is_admin: bool,
        added_by: UserId,
    ) -> Result<MemberId, HouseholdError> {
        // Check if user already exists in household
        if self
            .members
            .values()
            .any(|m| m.user_id() == user_id && m.is_active())
        {
            return Err(HouseholdError::MemberAlreadyExists);
        }

        let member = Member::new(self.id.into(), user_id, name, weight, is_admin)?;

        let member_id = member.id();
        self.members.insert(member_id, member);
        self.updated_at = OffsetDateTime::now_utc();

        self.add_event(DomainEvent::MemberAdded {
            household_id: self.id,
            member_id,
            user_id,
            added_by,
            occurred_at: self.updated_at,
        });

        Ok(member_id)
    }

    /// Removes a member (soft delete - marks as left)
    pub fn remove_member(
        &mut self,
        member_id: MemberId,
        removed_by: UserId,
    ) -> Result<(), HouseholdError> {
        let member = self
            .members
            .get(&member_id)
            .ok_or(HouseholdError::MemberNotFound)?;

        if !member.is_active() {
            return Err(HouseholdError::MemberNotFound);
        }

        let user_id = member.user_id();

        // Check if removing last admin
        if member.is_admin() {
            let active_admins = self.admin_members().len();
            if active_admins <= 1 {
                return Err(HouseholdError::LastAdmin);
            }
        }

        let member = self
            .members
            .get_mut(&member_id)
            .ok_or(HouseholdError::MemberNotFound)?;
        member.leave();
        self.updated_at = OffsetDateTime::now_utc();

        self.add_event(DomainEvent::MemberRemoved {
            household_id: self.id,
            member_id,
            user_id,
            removed_by,
            occurred_at: self.updated_at,
        });

        Ok(())
    }

    /// Updates a member's default weight
    pub fn update_member_weight(
        &mut self,
        member_id: MemberId,
        weight: Weight,
        updated_by: UserId,
    ) -> Result<(), HouseholdError> {
        let member = self
            .members
            .get(&member_id)
            .ok_or(HouseholdError::MemberNotFound)?;

        if !member.is_active() {
            return Err(HouseholdError::MemberNotFound);
        }

        let old_weight = member.weight_default();
        let user_id = member.user_id();

        let member = self
            .members
            .get_mut(&member_id)
            .ok_or(HouseholdError::MemberNotFound)?;
        member.update_weight(weight);
        self.updated_at = OffsetDateTime::now_utc();

        self.add_event(DomainEvent::MemberWeightUpdated {
            household_id: self.id,
            member_id,
            user_id,
            old_weight,
            new_weight: weight,
            updated_by,
            occurred_at: self.updated_at,
        });

        Ok(())
    }

    /// Updates household name
    pub fn update_name(&mut self, name: String) -> Result<(), HouseholdError> {
        if name.trim().is_empty() {
            return Err(HouseholdError::EmptyName);
        }
        self.name = name.trim().to_string();
        self.updated_at = OffsetDateTime::now_utc();
        Ok(())
    }

    /// Gets member by user_id
    pub fn get_member_by_user_id(&self, user_id: UserId) -> Option<&Member> {
        self.members
            .values()
            .find(|m| m.user_id() == user_id && m.is_active())
    }

    /// Drains events after persistence
    pub fn take_events(&mut self) -> Vec<DomainEvent> {
        std::mem::take(&mut self.events)
    }

    fn add_event(&mut self, event: DomainEvent) {
        self.events.push(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::household::domain::value_objects::Weight;

    #[test]
    fn household_create_emits_event() {
        let mut household = Household::create("Minha Casa".to_string(), UserId::default()).unwrap();
        let events = household.take_events();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], DomainEvent::HouseholdCreated { .. }));
    }

    #[test]
    fn household_add_member() {
        let mut household = Household::create("Casa".to_string(), UserId::default()).unwrap();
        let _ = household.take_events(); // drain creation event

        let new_user = UserId::default();
        let member_id = household
            .add_member(
                new_user,
                "Maria".to_string(),
                Weight::from_basis_points(5000).unwrap(),
                false,
                UserId::default(),
            )
            .unwrap();

        assert!(household.members().contains_key(&member_id));
        let events = household.take_events();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], DomainEvent::MemberAdded { .. }));
    }

    #[test]
    fn household_cannot_remove_last_admin() {
        let mut household = Household::create("Casa".to_string(), UserId::default()).unwrap();
        let _ = household.take_events();

        let admin_member = household.admin_members()[0].id();
        let result = household.remove_member(admin_member, UserId::default());
        assert!(matches!(result, Err(HouseholdError::LastAdmin)));
    }

    #[test]
    fn household_update_weight_emits_event() {
        let mut household = Household::create("Casa".to_string(), UserId::default()).unwrap();
        let _ = household.take_events();

        let new_user = UserId::default();
        let member_id = household
            .add_member(
                new_user,
                "Maria".to_string(),
                Weight::from_basis_points(5000).unwrap(),
                false,
                UserId::default(),
            )
            .unwrap();
        let _ = household.take_events();

        household
            .update_member_weight(
                member_id,
                Weight::from_basis_points(3000).unwrap(),
                UserId::default(),
            )
            .unwrap();
        let events = household.take_events();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], DomainEvent::MemberWeightUpdated { .. }));
    }
}
