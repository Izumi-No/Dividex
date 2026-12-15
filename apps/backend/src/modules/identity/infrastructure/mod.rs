pub mod api;
pub mod messaging;
pub mod persistence;
pub mod security;
pub mod vault;

#[cfg(test)]
mod vault_integration_test;

pub use api::{auth_routes, user_routes, AppError};
pub use messaging::{ValkeyEventPublisher, ValkeyEventPublisherBuilder, OutboxPublisher, OutboxPublisherConfig, TransactionalEventPublisher, OutboxEventPublisher};
pub use persistence::{SqlxSessionRepository, SqlxUserRepository, TypedUnitOfWork, UnitOfWorkFactory};
pub use security::Argon2PasswordHasher;
pub use vault::OpenBaoClient;