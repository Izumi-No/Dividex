pub mod api;
pub mod messaging;
pub mod persistence;
pub mod security;
pub mod vault;

#[cfg(test)]
mod vault_integration_test;

pub use api::{AppError, auth_routes, user_routes};
pub use messaging::{
    OutboxEventPublisher, OutboxPublisher, OutboxPublisherConfig, TransactionalEventPublisher,
    ValkeyEventPublisher, ValkeyEventPublisherBuilder,
};
pub use persistence::{
    SqlxSessionRepository, SqlxUserRepository, TypedUnitOfWork, UnitOfWorkFactory,
};
pub use security::Argon2PasswordHasher;
pub use vault::OpenBaoClient;
