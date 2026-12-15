//! Integration tests for the identity module
//!
//! Tests the complete authentication flow: register, login, refresh, logout, password change.

use std::sync::Arc;
use time::Duration;

use crate::integration::containers::TestContainers;
use backend::modules::identity::application::dtos::input::{
    ChangePasswordInput, LoginInput, RefreshInput, RegisterInput, RevokeInput,
};
use backend::modules::identity::application::errors::ApplicationError;
use backend::modules::identity::application::handlers::{AuthHandler, UserHandler};
use backend::modules::identity::application::ports::vault::VaultClient;
use backend::modules::identity::domain::UserId;
use backend::modules::identity::infrastructure::messaging::TransactionalEventPublisher as OutboxPublisher;
use backend::modules::identity::infrastructure::{
    Argon2PasswordHasher, OpenBaoClient, SqlxSessionRepository, SqlxUserRepository,
    UnitOfWorkFactory, ValkeyEventPublisherBuilder,
};

/// Test complete identity flow: register → login → refresh → logout
#[tokio::test]
async fn full_identity_flow() {
    let containers = TestContainers::new().await.unwrap();

    let publisher = ValkeyEventPublisherBuilder::new(containers.valkey_url(), "identity:events")
        .build()
        .await
        .unwrap();

    let vault = OpenBaoClient::from_env().await.unwrap();
    let paseto_keys = vault.get_paseto_keys().await.unwrap();

    let user_repo = Arc::new(SqlxUserRepository::new(containers.pg_pool.clone()));
    let session_repo = Arc::new(SqlxSessionRepository::new(containers.pg_pool.clone()));
    let publisher = Arc::new(publisher);
    let hasher = Arc::new(Argon2PasswordHasher::new());

    let auth_handler = Arc::new(AuthHandler::new(
        user_repo.clone(),
        session_repo.clone(),
        publisher.clone(),
        hasher.clone(),
        Duration::seconds(15 * 60),
        Duration::seconds(7 * 24 * 60 * 60),
        paseto_keys.clone(),
    ));

    let user_handler = Arc::new(UserHandler::new(user_repo, publisher, hasher));

    // 1. Register
    let register_input = RegisterInput {
        email: "test@test.com".into(),
        password: "password123".into(),
    };
    let user = user_handler.register(register_input).await.unwrap();
    assert_eq!(user.email, "test@test.com");
    assert_eq!(user.role, "member");

    let user_id = UserId::try_from(user.id.clone()).unwrap();

    // 2. Login
    let login_input = LoginInput {
        email: "test@test.com".into(),
        password: "password123".into(),
    };
    let tokens = auth_handler.login(login_input).await.unwrap();
    assert!(!tokens.access_token.is_empty());
    assert!(!tokens.refresh_token.is_empty());
    assert!(!tokens.session_id.is_empty());

    // 3. Get current user
    let me = user_handler.get_user(user_id).await.unwrap();
    assert_eq!(me.email, "test@test.com");

    // 4. Refresh token
    let refresh_input = RefreshInput {
        session_id: tokens.session_id.clone(),
        refresh_token: tokens.refresh_token.clone(),
    };
    let new_tokens = auth_handler.refresh_token(refresh_input).await.unwrap();
    assert_ne!(new_tokens.access_token, tokens.access_token);
    assert_ne!(new_tokens.refresh_token, tokens.refresh_token);
    assert_ne!(new_tokens.session_id, tokens.session_id);

    // 5. Old refresh token should fail (rotation)
    let old_refresh = RefreshInput {
        session_id: tokens.session_id,
        refresh_token: tokens.refresh_token,
    };
    let result = auth_handler.refresh_token(old_refresh).await;
    assert!(matches!(result, Err(ApplicationError::SessionExpired)));

    // 6. Logout with new session
    let revoke_input = RevokeInput {
        session_id: new_tokens.session_id.clone(),
    };
    auth_handler.logout(revoke_input).await.unwrap();

    // 7. Refresh after logout should fail
    let revoked_refresh = RefreshInput {
        session_id: new_tokens.session_id,
        refresh_token: new_tokens.refresh_token,
    };
    let result = auth_handler.refresh_token(revoked_refresh).await;
    assert!(matches!(result, Err(ApplicationError::SessionExpired)));
}

/// Test password change flow
#[tokio::test]
async fn password_change_flow() {
    let containers = TestContainers::new().await.unwrap();

    let publisher = ValkeyEventPublisherBuilder::new(containers.valkey_url(), "identity:events")
        .build()
        .await
        .unwrap();

    let vault = OpenBaoClient::from_env().await.unwrap();
    let paseto_keys = vault.get_paseto_keys().await.unwrap();

    let user_repo = Arc::new(SqlxUserRepository::new(containers.pg_pool.clone()));
    let session_repo = Arc::new(SqlxSessionRepository::new(containers.pg_pool.clone()));
    let publisher = Arc::new(publisher);
    let hasher = Arc::new(Argon2PasswordHasher::new());

    let auth_handler = Arc::new(AuthHandler::new(
        user_repo.clone(),
        session_repo.clone(),
        publisher.clone(),
        hasher.clone(),
        Duration::seconds(15 * 60),
        Duration::seconds(7 * 24 * 60 * 60),
        paseto_keys.clone(),
    ));

    let user_handler = Arc::new(UserHandler::new(user_repo, publisher, hasher));

    // Register and login
    let registered_user = user_handler
        .register(RegisterInput {
            email: "passchange@test.com".into(),
            password: "oldpassword123".into(),
        })
        .await
        .unwrap();

    let _login = auth_handler
        .login(LoginInput {
            email: "passchange@test.com".into(),
            password: "oldpassword123".into(),
        })
        .await
        .unwrap();

    // Change password
    let user_id = UserId::try_from(registered_user.id.clone()).unwrap();
    let _user = user_handler.get_user(user_id).await.unwrap();
    user_handler
        .change_password(
            user_id,
            ChangePasswordInput {
                current_password: "oldpassword123".into(),
                new_password: "newpassword456".into(),
            },
        )
        .await
        .unwrap();

    // Login with new password should work
    let new_login = auth_handler
        .login(LoginInput {
            email: "passchange@test.com".into(),
            password: "newpassword456".into(),
        })
        .await
        .unwrap();
    assert!(!new_login.access_token.is_empty());

    // Login with old password should fail
    let old_login = auth_handler
        .login(LoginInput {
            email: "passchange@test.com".into(),
            password: "oldpassword123".into(),
        })
        .await;
    assert!(matches!(
        old_login,
        Err(ApplicationError::InvalidCredentials)
    ));
}

/// Test concurrent refresh attempts (race condition protection)
#[tokio::test]
async fn concurrent_refresh_rotation() {
    let containers = TestContainers::new().await.unwrap();

    let _publisher = ValkeyEventPublisherBuilder::new(containers.valkey_url(), "identity:events")
        .build()
        .await
        .unwrap();

    let vault = OpenBaoClient::from_env().await.unwrap();
    let paseto_keys = vault.get_paseto_keys().await.unwrap();

    let user_repo = Arc::new(SqlxUserRepository::new(containers.pg_pool.clone()));
    let session_repo = Arc::new(SqlxSessionRepository::new(containers.pg_pool.clone()));
    let outbox_publisher = Arc::new(OutboxPublisher::new(containers.pg_pool.clone()));
    let hasher = Arc::new(Argon2PasswordHasher::new());

    let auth_handler = Arc::new(AuthHandler::new(
        user_repo.clone(),
        session_repo.clone(),
        outbox_publisher.clone(),
        hasher.clone(),
        Duration::seconds(15 * 60),
        Duration::seconds(7 * 24 * 60 * 60),
        paseto_keys.clone(),
    ));

    let user_handler = Arc::new(UserHandler::new(user_repo, outbox_publisher, hasher));

    let uow_factory = UnitOfWorkFactory::new(containers.pg_pool.clone());

    // Register and login
    user_handler
        .register(RegisterInput {
            email: "concurrent@test.com".into(),
            password: "password123".into(),
        })
        .await
        .unwrap();

    let login = auth_handler
        .login(LoginInput {
            email: "concurrent@test.com".into(),
            password: "password123".into(),
        })
        .await
        .unwrap();

    // Simulate concurrent refresh attempts using UnitOfWork (atomic transactions)
    let refresh_input = RefreshInput {
        session_id: login.session_id.clone(),
        refresh_token: login.refresh_token.clone(),
    };

    let handler = auth_handler.clone();
    let input = refresh_input.clone();
    let factory = uow_factory;

    let (r1, r2, r3) = tokio::join!(
        async {
            let mut uow = factory.begin().await.unwrap();
            let result = handler
                .refresh_token_with_uow(input.clone(), &mut uow)
                .await;
            uow.commit().await.unwrap();
            result
        },
        async {
            let mut uow = factory.begin().await.unwrap();
            let result = handler
                .refresh_token_with_uow(input.clone(), &mut uow)
                .await;
            uow.commit().await.unwrap();
            result
        },
        async {
            let mut uow = factory.begin().await.unwrap();
            let result = handler
                .refresh_token_with_uow(input.clone(), &mut uow)
                .await;
            uow.commit().await.unwrap();
            result
        },
    );

    let results = [r1, r2, r3];

    // Only one should succeed
    let success_count = results.iter().filter(|r| r.is_ok()).count();
    assert_eq!(
        success_count, 1,
        "Only one concurrent refresh should succeed"
    );

    // The other two should fail with SessionExpired
    let expired_count = results
        .iter()
        .filter(|r| matches!(r, Err(ApplicationError::SessionExpired)))
        .count();
    assert_eq!(
        expired_count, 2,
        "Other refreshes should fail with SessionExpired"
    );
}

/// Test duplicate registration fails
#[tokio::test]
async fn duplicate_registration_fails() {
    let containers = TestContainers::new().await.unwrap();

    let publisher = ValkeyEventPublisherBuilder::new(containers.valkey_url(), "identity:events")
        .build()
        .await
        .unwrap();

    let vault = OpenBaoClient::from_env().await.unwrap();
    let _paseto_keys = vault.get_paseto_keys().await.unwrap();

    let user_repo = Arc::new(SqlxUserRepository::new(containers.pg_pool.clone()));
    let _session_repo = Arc::new(SqlxSessionRepository::new(containers.pg_pool.clone()));
    let publisher = Arc::new(publisher);
    let hasher = Arc::new(Argon2PasswordHasher::new());

    let user_handler = Arc::new(UserHandler::new(user_repo, publisher, hasher));

    let input = RegisterInput {
        email: "duplicate@test.com".into(),
        password: "password123".into(),
    };

    // First registration succeeds
    user_handler.register(input.clone()).await.unwrap();

    // Second registration fails
    let result = user_handler.register(input).await;
    assert!(matches!(result, Err(ApplicationError::UserAlreadyExists)));
}

/// Test invalid login fails
#[tokio::test]
async fn invalid_login_fails() {
    let containers = TestContainers::new().await.unwrap();

    let publisher = ValkeyEventPublisherBuilder::new(containers.valkey_url(), "identity:events")
        .build()
        .await
        .unwrap();

    let vault = OpenBaoClient::from_env().await.unwrap();
    let paseto_keys = vault.get_paseto_keys().await.unwrap();

    let user_repo = Arc::new(SqlxUserRepository::new(containers.pg_pool.clone()));
    let session_repo = Arc::new(SqlxSessionRepository::new(containers.pg_pool.clone()));
    let publisher = Arc::new(publisher);
    let hasher = Arc::new(Argon2PasswordHasher::new());

    let auth_handler = Arc::new(AuthHandler::new(
        user_repo.clone(),
        session_repo.clone(),
        publisher.clone(),
        hasher.clone(),
        Duration::seconds(15 * 60),
        Duration::seconds(7 * 24 * 60 * 60),
        paseto_keys.clone(),
    ));

    let user_handler = Arc::new(UserHandler::new(user_repo, publisher, hasher));

    // Login without registration
    let result = auth_handler
        .login(LoginInput {
            email: "nonexistent@test.com".into(),
            password: "password123".into(),
        })
        .await;
    assert!(matches!(result, Err(ApplicationError::InvalidCredentials)));

    // Register then wrong password
    user_handler
        .register(RegisterInput {
            email: "wrongpass@test.com".into(),
            password: "password123".into(),
        })
        .await
        .unwrap();

    let result = auth_handler
        .login(LoginInput {
            email: "wrongpass@test.com".into(),
            password: "wrongpassword".into(),
        })
        .await;
    assert!(matches!(result, Err(ApplicationError::InvalidCredentials)));
}
