use time::OffsetDateTime;

use super::super::errors::IdentityError;
use super::super::events::DomainEvent;
use super::super::value_objects::{RefreshTokenHash, SessionId, UserId};

#[derive(Debug, Clone)]
pub struct RefreshSession {
    id: SessionId,
    user_id: UserId,
    token_hash: RefreshTokenHash,
    expires_at: OffsetDateTime,
    revoked_at: Option<OffsetDateTime>,
    created_at: OffsetDateTime,
    pending_events: Vec<DomainEvent>,
}

impl RefreshSession {
    pub fn issue(
        user_id: UserId,
        token_hash: RefreshTokenHash,
        expires_at: OffsetDateTime,
    ) -> Self {
        let now = OffsetDateTime::now_utc();
        let id = SessionId::default();
        let mut session = Self {
            id,
            user_id,
            token_hash,
            expires_at,
            revoked_at: None,
            created_at: now,
            pending_events: Vec::new(),
        };
        session.record_event(DomainEvent::RefreshSessionIssued {
            session_id: id,
            user_id,
            expires_at,
        });
        session
    }

    pub fn rehydrate(
        id: SessionId,
        user_id: UserId,
        token_hash: RefreshTokenHash,
        expires_at: OffsetDateTime,
        revoked_at: Option<OffsetDateTime>,
        created_at: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            user_id,
            token_hash,
            expires_at,
            revoked_at,
            created_at,
            pending_events: Vec::new(),
        }
    }

    pub fn id(&self) -> SessionId {
        self.id
    }

    pub fn user_id(&self) -> UserId {
        self.user_id
    }

    pub fn token_hash(&self) -> &RefreshTokenHash {
        &self.token_hash
    }

    pub fn expires_at(&self) -> OffsetDateTime {
        self.expires_at
    }

    pub fn revoked_at(&self) -> Option<OffsetDateTime> {
        self.revoked_at
    }

    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    pub fn is_active(&self, now: OffsetDateTime) -> bool {
        self.revoked_at.is_none() && now < self.expires_at
    }

    pub fn revoke(&mut self, now: OffsetDateTime) -> Result<(), IdentityError> {
        if self.revoked_at.is_some() {
            return Err(IdentityError::SessionAlreadyRevoked);
        }
        self.revoked_at = Some(now);
        self.record_event(DomainEvent::RefreshSessionRevoked {
            session_id: self.id,
            user_id: self.user_id,
        });
        Ok(())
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
    use super::*;
    use time::Duration;

    #[test]
    fn refresh_session_lifecycle() {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut session = RefreshSession::issue(
            UserId::default(),
            "sha256:token".into(),
            now + Duration::days(7),
        );

        assert!(session.is_active(now));
        assert!(!session.is_active(now + Duration::days(7)));

        session.revoke(now + Duration::minutes(1)).unwrap();
        assert!(!session.is_active(now + Duration::minutes(2)));
        assert_eq!(
            session.revoke(now + Duration::minutes(3)),
            Err(IdentityError::SessionAlreadyRevoked)
        );
    }

    #[test]
    fn issue_emits_event() {
        let mut session = RefreshSession::issue(
            UserId::default(),
            "sha256:token".into(),
            OffsetDateTime::UNIX_EPOCH + Duration::days(7),
        );
        let events = session.take_events();
        assert_eq!(events.len(), 1);
        matches!(events[0], DomainEvent::RefreshSessionIssued { .. });
    }

    #[test]
    fn revoke_emits_event() {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut session = RefreshSession::issue(
            UserId::default(),
            "sha256:token".into(),
            now + Duration::days(7),
        );
        session.take_events(); // clear issue event
        session.revoke(now + Duration::minutes(1)).unwrap();
        let events = session.take_events();
        assert_eq!(events.len(), 1);
        matches!(events[0], DomainEvent::RefreshSessionRevoked { .. });
    }

    #[test]
    fn rehydrate_does_not_emit_events() {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut session = RefreshSession::rehydrate(
            SessionId::default(),
            UserId::default(),
            "sha256:token".into(),
            now + Duration::days(7),
            None,
            now,
        );
        let events = session.take_events();
        assert_eq!(events.len(), 0);
    }
}
