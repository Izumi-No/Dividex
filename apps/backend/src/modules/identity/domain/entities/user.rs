use super::super::errors::IdentityError;
use super::super::events::DomainEvent;
use super::super::value_objects::{Email, PasswordHash, Role, UserId};
use time::OffsetDateTime;

#[derive(Debug, Clone)]
pub struct User {
    id: UserId,
    email: Email,
    role: Role,
    password_hash: PasswordHash,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    pending_events: Vec<DomainEvent>,
}

impl User {
    pub fn register(email: Email, role: Role, password_hash: PasswordHash) -> Self {
        let now = OffsetDateTime::now_utc();
        let id = UserId::default();
        let mut user = Self {
            id,
            email: email.clone(),
            role,
            password_hash,
            created_at: now,
            updated_at: now,
            pending_events: Vec::new(),
        };
        user.record_event(DomainEvent::UserRegistered {
            user_id: id,
            email,
            role,
        });
        user
    }

    pub fn rehydrate(
        id: UserId,
        email: Email,
        role: Role,
        password_hash: PasswordHash,
        created_at: OffsetDateTime,
        updated_at: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            email,
            role,
            password_hash,
            created_at,
            updated_at,
            pending_events: Vec::new(),
        }
    }

    pub fn id(&self) -> UserId {
        self.id
    }

    pub fn email(&self) -> &Email {
        &self.email
    }

    pub fn role(&self) -> Role {
        self.role
    }

    pub fn password_hash(&self) -> &PasswordHash {
        &self.password_hash
    }

    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    pub fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }

    pub fn change_password(&mut self, new_hash: PasswordHash) {
        self.password_hash = new_hash;
        self.updated_at = OffsetDateTime::now_utc();
        self.record_event(DomainEvent::UserPasswordChanged { user_id: self.id });
    }

    pub fn demote_to_member(&mut self, active_admins: usize) -> Result<(), IdentityError> {
        if self.role == Role::Admin && active_admins <= 1 {
            return Err(IdentityError::LastAdmin);
        }
        let old_role = self.role;
        self.role = Role::Member;
        self.updated_at = OffsetDateTime::now_utc();
        self.record_event(DomainEvent::UserDemoted {
            user_id: self.id,
            old_role,
        });
        Ok(())
    }

    pub fn ensure_removable(&self, active_admins: usize) -> Result<(), IdentityError> {
        if self.role == Role::Admin && active_admins <= 1 {
            return Err(IdentityError::LastAdmin);
        }
        Ok(())
    }

    pub fn mark_removed(&mut self) {
        self.record_event(DomainEvent::UserRemoved { user_id: self.id });
    }

    pub fn take_events(&mut self) -> Vec<DomainEvent> {
        std::mem::take(&mut self.pending_events)
    }

    fn record_event(&mut self, event: DomainEvent) {
        self.pending_events.push(event);
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::value_objects::{PasswordHash, Role};
    use super::*;

    #[test]
    fn cannot_demote_or_remove_last_admin() {
        let mut user = User::register(
            "admin@casa.br".parse().unwrap(),
            Role::Admin,
            PasswordHash::from("$argon2id$hash".to_owned()),
        );

        assert_eq!(user.demote_to_member(1), Err(IdentityError::LastAdmin));
        assert_eq!(user.ensure_removable(1), Err(IdentityError::LastAdmin));

        user.demote_to_member(2).unwrap();
        assert_eq!(user.role(), Role::Member);
    }

    #[test]
    fn register_emits_event() {
        let mut user = User::register(
            "test@test.com".parse().unwrap(),
            Role::Member,
            PasswordHash::from("$argon2id$hash".to_owned()),
        );
        let events = user.take_events();
        assert_eq!(events.len(), 1);
        matches!(events[0], DomainEvent::UserRegistered { .. });
    }

    #[test]
    fn change_password_emits_event() {
        let mut user = User::register(
            "test@test.com".parse().unwrap(),
            Role::Member,
            PasswordHash::from("$argon2id$hash".to_owned()),
        );
        user.take_events(); // clear registration event
        user.change_password(PasswordHash::from("$argon2id$newhash".to_owned()));
        let events = user.take_events();
        assert_eq!(events.len(), 1);
        matches!(events[0], DomainEvent::UserPasswordChanged { .. });
    }

    #[test]
    fn demote_emits_event() {
        let mut user = User::register(
            "admin@test.com".parse().unwrap(),
            Role::Admin,
            PasswordHash::from("$argon2id$hash".to_owned()),
        );
        user.take_events();
        user.demote_to_member(2).unwrap();
        let events = user.take_events();
        assert_eq!(events.len(), 1);
        matches!(
            events[0],
            DomainEvent::UserDemoted {
                old_role: Role::Admin,
                ..
            }
        );
    }

    #[test]
    fn rehydrate_does_not_emit_events() {
        let now = OffsetDateTime::now_utc();
        let mut user = User::rehydrate(
            UserId::default(),
            "test@test.com".parse().unwrap(),
            Role::Member,
            PasswordHash::from("$argon2id$hash".to_owned()),
            now,
            now,
        );
        let events = user.take_events();
        assert_eq!(events.len(), 0);
    }
}
