use super::value_objects::{Email, Role, SessionId, UserId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum DomainEvent {
    UserRegistered {
        user_id: UserId,
        email: Email,
        role: Role,
    },
    UserPasswordChanged {
        user_id: UserId,
    },
    UserDemoted {
        user_id: UserId,
        old_role: Role,
    },
    UserRemoved {
        user_id: UserId,
    },
    RefreshSessionIssued {
        session_id: SessionId,
        user_id: UserId,
        expires_at: time::OffsetDateTime,
    },
    RefreshSessionRevoked {
        session_id: SessionId,
        user_id: UserId,
    },
}

impl DomainEvent {
    pub fn event_type(&self) -> &'static str {
        match self {
            DomainEvent::UserRegistered { .. } => "user.registered",
            DomainEvent::UserPasswordChanged { .. } => "user.password_changed",
            DomainEvent::UserDemoted { .. } => "user.demoted",
            DomainEvent::UserRemoved { .. } => "user.removed",
            DomainEvent::RefreshSessionIssued { .. } => "session.issued",
            DomainEvent::RefreshSessionRevoked { .. } => "session.revoked",
        }
    }

    pub fn aggregate_type(&self) -> &'static str {
        match self {
            DomainEvent::UserRegistered { .. }
            | DomainEvent::UserPasswordChanged { .. }
            | DomainEvent::UserDemoted { .. }
            | DomainEvent::UserRemoved { .. } => "user",
            DomainEvent::RefreshSessionIssued { .. }
            | DomainEvent::RefreshSessionRevoked { .. } => "session",
        }
    }

    pub fn aggregate_id(&self) -> UserId {
        match self {
            DomainEvent::UserRegistered { user_id, .. }
            | DomainEvent::UserPasswordChanged { user_id }
            | DomainEvent::UserDemoted { user_id, .. }
            | DomainEvent::UserRemoved { user_id }
            | DomainEvent::RefreshSessionIssued { user_id, .. }
            | DomainEvent::RefreshSessionRevoked { user_id, .. } => *user_id,
        }
    }
}
