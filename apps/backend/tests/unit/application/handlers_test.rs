//! Unit tests for application handlers using mockall
//!
//! Tests handler logic with mocked ports.

use backend::modules::identity::application::dtos::input::{
    ChangePasswordInput, LoginInput, RefreshInput, RegisterInput, RevokeInput,
};
use backend::modules::identity::application::errors::ApplicationError;
use backend::modules::identity::application::handlers::auth_handler::PasetoKeys;
use backend::modules::identity::application::handlers::{AuthHandler, UserHandler};
use backend::modules::identity::application::ports::{
    EventPublishError, EventPublisher, PasswordHashError, PasswordHasher, SessionRepository,
    UserRepository, UserRepositoryError,
};
use backend::modules::identity::domain::{
    DomainEvent, Email, PasswordHash, PlainPassword, RefreshSession, RefreshTokenHash, Role,
    SessionId, User, UserId,
};
use mockall::{mock, predicate::*};
use sha2::Digest;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};

// Mock implementations using mock! macro
mock! {
    pub UserRepo {}
    #[async_trait::async_trait]
    impl UserRepository for UserRepo {
        async fn save(&self, user: &User) -> Result<(), UserRepositoryError>;
        async fn find_by_id(&self, id: &UserId) -> Result<Option<User>, UserRepositoryError>;
        async fn find_by_email(&self, email: &Email) -> Result<Option<User>, UserRepositoryError>;
        async fn find_all(&self) -> Result<Vec<User>, UserRepositoryError>;
        async fn delete(&self, id: &UserId) -> Result<(), UserRepositoryError>;
        async fn count_active_admins(&self) -> Result<usize, UserRepositoryError>;
    }
}

mock! {
    pub SessionRepo {}
    #[async_trait::async_trait]
    impl SessionRepository for SessionRepo {
        async fn save(&self, session: &RefreshSession) -> Result<(), UserRepositoryError>;
        async fn find_by_id(&self, id: &SessionId) -> Result<Option<RefreshSession>, UserRepositoryError>;
        async fn find_active_by_user_id(&self, user_id: &UserId) -> Result<Vec<RefreshSession>, UserRepositoryError>;
        async fn revoke_all_for_user(&self, user_id: &UserId) -> Result<(), UserRepositoryError>;
    }
}

mock! {
    pub EventPub {}
    #[async_trait::async_trait]
    impl EventPublisher for EventPub {
        async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError>;
    }
}

mock! {
    pub PassHasher {}
    #[async_trait::async_trait]
    impl PasswordHasher for PassHasher {
        async fn hash(&self, password: &PlainPassword) -> Result<PasswordHash, PasswordHashError>;
        async fn verify(&self, password: &PlainPassword, hash: &PasswordHash) -> Result<bool, PasswordHashError>;
    }
}

// Helper to create test PasetoKeys
fn test_paseto_keys() -> PasetoKeys {
    PasetoKeys::generate()
}

// Helper to create test user
fn test_user() -> User {
    let id = UserId::from(uuid::Uuid::now_v7());
    let email = Email::try_from("test@test.com").unwrap();
    let password_hash = PasswordHash::from("$argon2id$v=19$m=19456,t=2,p=1$test".to_string());
    User::rehydrate(
        id,
        email,
        Role::Member,
        password_hash,
        OffsetDateTime::now_utc(),
        OffsetDateTime::now_utc(),
    )
}

#[cfg(test)]
mod user_handler_tests {
    use super::*;

    #[tokio::test]
    async fn register_creates_user_and_emits_event() {
        let mut mock_repo = MockUserRepo::new();
        let mut mock_publisher = MockEventPub::new();
        let mut mock_hasher = MockPassHasher::new();

        let email = Email::try_from("new@test.com").unwrap();
        let password_hash = PasswordHash::from("hashed".to_string());

        mock_hasher
            .expect_hash()
            .with(eq(PlainPassword::try_from("password123").unwrap()))
            .returning(move |_| Ok(password_hash.clone()));

        mock_repo
            .expect_find_by_email()
            .with(eq(email.clone()))
            .returning(|_| Ok(None));

        mock_repo
            .expect_save()
            .withf(move |u| u.email() == &email)
            .returning(|_| Ok(()));

        mock_publisher.expect_publish().returning(|_| Ok(()));

        let user_handler = UserHandler::new(
            Arc::new(mock_repo),
            Arc::new(mock_publisher),
            Arc::new(mock_hasher),
        );

        let result = user_handler
            .register(RegisterInput {
                email: "new@test.com".into(),
                password: "password123".into(),
            })
            .await;

        assert!(result.is_ok());
        let user = result.unwrap();
        assert_eq!(user.email, "new@test.com");
    }

    #[tokio::test]
    async fn register_fails_when_user_exists() {
        let mut mock_repo = MockUserRepo::new();
        let mock_publisher = MockEventPub::new();
        let mut mock_hasher = MockPassHasher::new();

        let email = Email::try_from("existing@test.com").unwrap();
        let password_hash = PasswordHash::from("hashed".to_string());

        // hash is called first by RegisterUser::try_from_input
        mock_hasher
            .expect_hash()
            .with(eq(PlainPassword::try_from("password123").unwrap()))
            .returning(move |_| Ok(password_hash.clone()));

        mock_repo
            .expect_find_by_email()
            .with(eq(email))
            .returning(move |_| Ok(Some(test_user())));

        // save and publish should NOT be called because we return early

        let user_handler = UserHandler::new(
            Arc::new(mock_repo),
            Arc::new(mock_publisher),
            Arc::new(mock_hasher),
        );

        let result = user_handler
            .register(RegisterInput {
                email: "existing@test.com".into(),
                password: "password123".into(),
            })
            .await;

        assert!(matches!(result, Err(ApplicationError::UserAlreadyExists)));
    }

    #[tokio::test]
    async fn get_user_returns_user() {
        let mut mock_repo = MockUserRepo::new();
        let mock_publisher = MockEventPub::new();

        let user = test_user();
        let user_id = user.id();

        mock_repo
            .expect_find_by_id()
            .with(eq(user_id))
            .returning(move |_| Ok(Some(user.clone())));

        let user_handler = UserHandler::new(
            Arc::new(mock_repo),
            Arc::new(mock_publisher),
            Arc::new(MockPassHasher::new()),
        );

        let result = user_handler.get_user(user_id).await;

        assert!(result.is_ok());
        let user_view = result.unwrap();
        assert_eq!(user_view.id, user_id.to_string());
    }

    #[tokio::test]
    async fn get_user_fails_when_not_found() {
        let mut mock_repo = MockUserRepo::new();

        let user_id = UserId::from(uuid::Uuid::now_v7());

        mock_repo
            .expect_find_by_id()
            .with(eq(user_id))
            .returning(|_| Ok(None));

        let user_handler = UserHandler::new(
            Arc::new(mock_repo),
            Arc::new(MockEventPub::new()),
            Arc::new(MockPassHasher::new()),
        );

        let result = user_handler.get_user(user_id).await;

        assert!(matches!(result, Err(ApplicationError::UserNotFound)));
    }

    #[tokio::test]
    async fn change_password_updates_hash_and_emits_event() {
        let mut mock_repo = MockUserRepo::new();
        let mut mock_publisher = MockEventPub::new();
        let mut mock_hasher = MockPassHasher::new();

        let user = test_user();
        let user_id = user.id();
        let new_hash = PasswordHash::from("new_hashed".to_string());

        mock_repo
            .expect_find_by_id()
            .with(eq(user_id))
            .returning(move |_| Ok(Some(user.clone())));

        mock_hasher.expect_verify().returning(|_, _| Ok(true));

        mock_hasher
            .expect_hash()
            .with(eq(PlainPassword::try_from("newpassword456").unwrap()))
            .returning(move |_| Ok(new_hash.clone()));

        mock_repo
            .expect_save()
            .withf(move |u| u.password_hash().as_ref() == "new_hashed")
            .returning(|_| Ok(()));

        mock_publisher.expect_publish().returning(|_| Ok(()));

        let user_handler = UserHandler::new(
            Arc::new(mock_repo),
            Arc::new(mock_publisher),
            Arc::new(mock_hasher),
        );

        let result = user_handler
            .change_password(
                user_id,
                ChangePasswordInput {
                    current_password: "oldpassword123".into(),
                    new_password: "newpassword456".into(),
                },
            )
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn change_password_fails_with_wrong_current_password() {
        let mut mock_repo = MockUserRepo::new();
        let mut mock_hasher = MockPassHasher::new();

        let user = test_user();
        let user_id = user.id();

        mock_repo
            .expect_find_by_id()
            .with(eq(user_id))
            .returning(move |_| Ok(Some(test_user())));

        mock_hasher.expect_verify().returning(|_, _| Ok(false));

        let user_handler = UserHandler::new(
            Arc::new(mock_repo),
            Arc::new(MockEventPub::new()),
            Arc::new(mock_hasher),
        );

        let result = user_handler
            .change_password(
                user_id,
                ChangePasswordInput {
                    current_password: "wrongpassword".into(),
                    new_password: "newpassword456".into(),
                },
            )
            .await;

        assert!(matches!(result, Err(ApplicationError::InvalidCredentials)));
    }
}

#[cfg(test)]
mod auth_handler_tests {
    use super::*;

    #[tokio::test]
    async fn login_succeeds_with_valid_credentials() {
        let mut mock_repo = MockUserRepo::new();
        let mut mock_session_repo = MockSessionRepo::new();
        let mut mock_publisher = MockEventPub::new();
        let mut mock_hasher = MockPassHasher::new();
        let paseto_keys = test_paseto_keys();

        let user = test_user();
        let email = user.email().clone();

        mock_repo
            .expect_find_by_email()
            .with(eq(email.clone()))
            .returning(move |_| Ok(Some(user.clone())));

        mock_hasher.expect_verify().returning(|_, _| Ok(true));

        mock_session_repo.expect_save().returning(|_| Ok(()));

        mock_publisher.expect_publish().returning(|_| Ok(()));

        let auth_handler = AuthHandler::new(
            Arc::new(mock_repo),
            Arc::new(mock_session_repo),
            Arc::new(mock_publisher),
            Arc::new(mock_hasher),
            Duration::seconds(15 * 60),
            Duration::seconds(7 * 24 * 60 * 60),
            paseto_keys,
        );

        let result = auth_handler
            .login(LoginInput {
                email: "test@test.com".into(),
                password: "password123".into(),
            })
            .await;

        assert!(result.is_ok());
        let tokens = result.unwrap();
        assert!(!tokens.access_token.is_empty());
        assert!(!tokens.refresh_token.is_empty());
    }

    #[tokio::test]
    async fn login_fails_with_invalid_password() {
        let mut mock_repo = MockUserRepo::new();
        let mut mock_hasher = MockPassHasher::new();
        let paseto_keys = test_paseto_keys();

        let user = test_user();
        let email = user.email().clone();

        mock_repo
            .expect_find_by_email()
            .with(eq(email))
            .returning(move |_| Ok(Some(test_user())));

        mock_hasher.expect_verify().returning(|_, _| Ok(false));

        let auth_handler = AuthHandler::new(
            Arc::new(mock_repo),
            Arc::new(MockSessionRepo::new()),
            Arc::new(MockEventPub::new()),
            Arc::new(mock_hasher),
            Duration::seconds(15 * 60),
            Duration::seconds(7 * 24 * 60 * 60),
            paseto_keys,
        );

        let result = auth_handler
            .login(LoginInput {
                email: "test@test.com".into(),
                password: "wrongpassword".into(),
            })
            .await;

        assert!(matches!(result, Err(ApplicationError::InvalidCredentials)));
    }

    #[tokio::test]
    async fn refresh_token_rotates_and_revokes_old() {
        let mock_repo = MockUserRepo::new();
        let mut mock_session_repo = MockSessionRepo::new();
        let mut mock_publisher = MockEventPub::new();
        let paseto_keys = test_paseto_keys();

        let user_id = UserId::from(uuid::Uuid::now_v7());
        let session_id = SessionId::from(uuid::Uuid::now_v7());

        // Generate a token and its proper hash
        let refresh_token = "test_refresh_token_123";
        let mut hasher = sha2::Sha256::new();
        hasher.update(refresh_token.as_bytes());
        let result = hasher.finalize();
        let token_hash = RefreshTokenHash::from(format!("sha256:{:x}", result));

        let now = OffsetDateTime::now_utc();
        let expires_at = now + Duration::days(7);

        let old_session = RefreshSession::rehydrate(
            session_id,
            user_id,
            token_hash.clone(),
            expires_at,
            None,
            now,
        );

        mock_session_repo
            .expect_find_by_id()
            .with(eq(session_id))
            .returning(move |_| Ok(Some(old_session.clone())));

        // Save called twice: once for revoking old, once for new session
        mock_session_repo
            .expect_save()
            .times(2)
            .returning(|_| Ok(()));

        // Publish called twice: once for old session revoked event, once for new session issued event
        mock_publisher
            .expect_publish()
            .times(2)
            .returning(|_| Ok(()));

        let auth_handler = AuthHandler::new(
            Arc::new(mock_repo),
            Arc::new(mock_session_repo),
            Arc::new(mock_publisher),
            Arc::new(MockPassHasher::new()),
            Duration::seconds(15 * 60),
            Duration::seconds(7 * 24 * 60 * 60),
            paseto_keys,
        );

        let result = auth_handler
            .refresh_token(RefreshInput {
                session_id: session_id.to_string(),
                refresh_token: refresh_token.into(),
            })
            .await;

        if let Err(ref e) = result {
            eprintln!("Error: {:?}", e);
        }
        assert!(result.is_ok());
        let tokens = result.unwrap();
        assert!(!tokens.access_token.is_empty());
        assert!(!tokens.refresh_token.is_empty());
    }

    #[tokio::test]
    async fn refresh_token_fails_with_wrong_token() {
        let mut mock_session_repo = MockSessionRepo::new();
        let paseto_keys = test_paseto_keys();

        let user_id = UserId::from(uuid::Uuid::now_v7());
        let session_id = SessionId::from(uuid::Uuid::now_v7());
        let token_hash = RefreshTokenHash::from("correct_hash".to_string());
        let now = OffsetDateTime::now_utc();
        let expires_at = now + Duration::days(7);

        let session =
            RefreshSession::rehydrate(session_id, user_id, token_hash, expires_at, None, now);

        mock_session_repo
            .expect_find_by_id()
            .with(eq(session_id))
            .returning(move |_| Ok(Some(session.clone())));

        let auth_handler = AuthHandler::new(
            Arc::new(MockUserRepo::new()),
            Arc::new(mock_session_repo),
            Arc::new(MockEventPub::new()),
            Arc::new(MockPassHasher::new()),
            Duration::seconds(15 * 60),
            Duration::seconds(7 * 24 * 60 * 60),
            paseto_keys,
        );

        let result = auth_handler
            .refresh_token(RefreshInput {
                session_id: session_id.to_string(),
                refresh_token: "wrong_token".into(),
            })
            .await;

        assert!(matches!(result, Err(ApplicationError::InvalidToken)));
    }

    #[tokio::test]
    async fn logout_revokes_session() {
        let mut mock_session_repo = MockSessionRepo::new();
        let mut mock_publisher = MockEventPub::new();
        let paseto_keys = test_paseto_keys();

        let session_id = SessionId::from(uuid::Uuid::now_v7());
        let user_id = UserId::from(uuid::Uuid::now_v7());
        let now = OffsetDateTime::now_utc();
        let expires_at = now + Duration::days(7);
        let token_hash = RefreshTokenHash::from("token_hash".to_string());

        let session =
            RefreshSession::rehydrate(session_id, user_id, token_hash, expires_at, None, now);

        mock_session_repo
            .expect_find_by_id()
            .with(eq(session_id))
            .returning(move |_| Ok(Some(session.clone())));

        mock_session_repo.expect_save().returning(|_| Ok(()));

        mock_publisher.expect_publish().returning(|_| Ok(()));

        let auth_handler = AuthHandler::new(
            Arc::new(MockUserRepo::new()),
            Arc::new(mock_session_repo),
            Arc::new(mock_publisher),
            Arc::new(MockPassHasher::new()),
            Duration::seconds(15 * 60),
            Duration::seconds(7 * 24 * 60 * 60),
            paseto_keys,
        );

        let result = auth_handler
            .logout(RevokeInput {
                session_id: session_id.to_string(),
            })
            .await;

        assert!(result.is_ok());
    }
}
