use crate::modules::identity::application::commands::{Login, RefreshToken, RevokeSession};
use crate::modules::identity::application::dtos::input::{LoginInput, RefreshInput, RevokeInput};
use crate::modules::identity::application::dtos::output::AuthTokens;
use crate::modules::identity::application::errors::ApplicationError;
use crate::modules::identity::application::ports::event_publisher::TransactionalEventPublisher;
use crate::modules::identity::application::ports::{
    EventPublisher, PasswordHasher, SessionRepository, UserRepository,
};
use crate::modules::identity::domain::{RefreshSession, RefreshTokenHash, UserId};
use crate::modules::identity::infrastructure::persistence::TypedUnitOfWork;
use rusty_paseto::prelude::{CustomClaim, *};
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

pub struct PasetoKeys {
    pub symmetric_key: PasetoSymmetricKey<V4, Local>,
}

impl Clone for PasetoKeys {
    fn clone(&self) -> Self {
        // PasetoSymmetricKey doesn't implement Clone, so we need to reconstruct from bytes
        let key_bytes = self.symmetric_key.as_ref();
        Self {
            symmetric_key: PasetoSymmetricKey::<V4, Local>::from(
                Key::<32>::try_from(key_bytes).expect("valid key"),
            ),
        }
    }
}

impl PasetoKeys {
    pub fn new(symmetric_key: PasetoSymmetricKey<V4, Local>) -> Self {
        Self { symmetric_key }
    }

    pub fn generate() -> Self {
        Self {
            symmetric_key: PasetoSymmetricKey::<V4, Local>::from(
                Key::<32>::try_new_random().expect("key generation"),
            ),
        }
    }
}

pub struct AuthHandler<R, S, P, H>
where
    R: UserRepository,
    S: SessionRepository,
    P: EventPublisher,
    H: PasswordHasher,
{
    user_repo: R,
    session_repo: S,
    publisher: P,
    hasher: H,
    access_token_ttl: Duration,
    refresh_token_ttl: Duration,
    paseto_keys: PasetoKeys,
}

impl<R, S, P, H> AuthHandler<R, S, P, H>
where
    R: UserRepository,
    S: SessionRepository,
    P: EventPublisher,
    H: PasswordHasher,
{
    pub fn new(
        user_repo: R,
        session_repo: S,
        publisher: P,
        hasher: H,
        access_token_ttl: Duration,
        refresh_token_ttl: Duration,
        paseto_keys: PasetoKeys,
    ) -> Self {
        Self {
            user_repo,
            session_repo,
            publisher,
            hasher,
            access_token_ttl,
            refresh_token_ttl,
            paseto_keys,
        }
    }

    pub async fn login(&self, input: LoginInput) -> Result<AuthTokens, ApplicationError> {
        let cmd = Login::try_from_input(input)?;
        let user = self
            .user_repo
            .find_by_email(&cmd.email)
            .await?
            .ok_or(ApplicationError::InvalidCredentials)?;

        if !self
            .hasher
            .verify(&cmd.password, user.password_hash())
            .await?
        {
            return Err(ApplicationError::InvalidCredentials);
        }

        let now = OffsetDateTime::now_utc();
        let access_expires_at = now + self.access_token_ttl;
        let refresh_expires_at = now + self.refresh_token_ttl;

        let session_id = Uuid::now_v7();
        let refresh_token =
            self.generate_refresh_token(user.id(), session_id, refresh_expires_at)?;
        let token_hash = hash_token(&refresh_token);
        let mut session = RefreshSession::rehydrate(
            session_id.into(),
            user.id(),
            token_hash,
            refresh_expires_at,
            None,
            now,
        );

        self.session_repo.save(&session).await?;
        self.publisher.publish(session.take_events()).await?;

        let access_token = self.generate_access_token(user.id(), session_id, access_expires_at)?;

        Ok(AuthTokens {
            access_token,
            refresh_token,
            access_expires_at: access_expires_at
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default(),
            refresh_expires_at: refresh_expires_at
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default(),
            session_id: session_id.to_string(),
        })
    }

    pub async fn refresh_token(&self, input: RefreshInput) -> Result<AuthTokens, ApplicationError> {
        let cmd = RefreshToken::try_from_input(input)?;
        let mut session = self
            .session_repo
            .find_by_id(&cmd.session_id)
            .await?
            .ok_or(ApplicationError::SessionNotFound)?;

        if !session.is_active(OffsetDateTime::now_utc()) {
            return Err(ApplicationError::SessionExpired);
        }

        let provided_hash = hash_token(&cmd.refresh_token);
        if session.token_hash().as_ref() != provided_hash.as_ref() {
            return Err(ApplicationError::InvalidToken);
        }

        let user_id = session.user_id();
        let now = OffsetDateTime::now_utc();
        let access_expires_at = now + self.access_token_ttl;
        let refresh_expires_at = now + self.refresh_token_ttl;

        // Revoke the old session
        session.revoke(now)?;
        self.session_repo.save(&session).await?;
        self.publisher.publish(session.take_events()).await?;

        let new_session_id = Uuid::now_v7();
        let new_refresh_token =
            self.generate_refresh_token(user_id, new_session_id, refresh_expires_at)?;
        let new_token_hash = hash_token(&new_refresh_token);

        let mut new_session = RefreshSession::rehydrate(
            new_session_id.into(),
            user_id,
            new_token_hash,
            refresh_expires_at,
            None,
            now,
        );

        self.session_repo.save(&new_session).await?;
        self.publisher.publish(new_session.take_events()).await?;

        let access_token =
            self.generate_access_token(user_id, new_session_id, access_expires_at)?;

        Ok(AuthTokens {
            access_token,
            refresh_token: new_refresh_token,
            access_expires_at: access_expires_at
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default(),
            refresh_expires_at: refresh_expires_at
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default(),
            session_id: new_session_id.to_string(),
        })
    }

    pub async fn logout(&self, input: RevokeInput) -> Result<(), ApplicationError> {
        let cmd = RevokeSession::try_from_input(input)?;
        let mut session = self
            .session_repo
            .find_by_id(&cmd.session_id)
            .await?
            .ok_or(ApplicationError::SessionNotFound)?;

        session.revoke(OffsetDateTime::now_utc())?;
        self.session_repo.save(&session).await?;
        self.publisher.publish(session.take_events()).await?;

        Ok(())
    }

    fn generate_access_token(
        &self,
        user_id: UserId,
        session_id: Uuid,
        expires_at: OffsetDateTime,
    ) -> Result<String, ApplicationError> {
        let now = OffsetDateTime::now_utc();
        let ttl = expires_at - now;
        let ttl_duration = std::time::Duration::from_secs(ttl.whole_seconds() as u64);

        let token = PasetoBuilder::<V4, Local>::default()
            .issuer("dividex")
            .subject(&user_id.to_string())
            .audience("dividex-api")
            .token_identifier(&session_id.to_string())
            .expires_in(ttl_duration)
            .set_claim(
                CustomClaim::new("type", "access")
                    .map_err(|e| ApplicationError::Validation(e.to_string()))?,
            )
            .build(&self.paseto_keys.symmetric_key)
            .map_err(|e| {
                ApplicationError::Validation(format!("failed to create access token: {}", e))
            })?;
        Ok(token)
    }

    fn generate_refresh_token(
        &self,
        user_id: UserId,
        session_id: Uuid,
        expires_at: OffsetDateTime,
    ) -> Result<String, ApplicationError> {
        let now = OffsetDateTime::now_utc();
        let ttl = expires_at - now;
        let ttl_duration = std::time::Duration::from_secs(ttl.whole_seconds() as u64);

        let token = PasetoBuilder::<V4, Local>::default()
            .issuer("dividex")
            .subject(&user_id.to_string())
            .audience("dividex-api")
            .token_identifier(&session_id.to_string())
            .expires_in(ttl_duration)
            .set_claim(
                CustomClaim::new("type", "refresh")
                    .map_err(|e| ApplicationError::Validation(e.to_string()))?,
            )
            .build(&self.paseto_keys.symmetric_key)
            .map_err(|e| {
                ApplicationError::Validation(format!("failed to create refresh token: {}", e))
            })?;
        Ok(token)
    }
}

fn hash_token(token: &str) -> RefreshTokenHash {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    let result = hasher.finalize();
    RefreshTokenHash::from(format!("sha256:{:x}", result))
}

/// UnitOfWork-based methods for atomic operations
impl<R, S, P, H> AuthHandler<R, S, P, H>
where
    R: UserRepository,
    S: SessionRepository,
    P: TransactionalEventPublisher,
    H: PasswordHasher,
{
    /// Login using UnitOfWork for atomic save + event publishing
    pub async fn login_with_uow(
        &self,
        input: LoginInput,
        uow: &mut TypedUnitOfWork,
    ) -> Result<AuthTokens, ApplicationError> {
        let cmd = Login::try_from_input(input)?;
        let user = uow
            .find_user_by_email(&cmd.email)
            .await?
            .ok_or(ApplicationError::InvalidCredentials)?;

        if !self
            .hasher
            .verify(&cmd.password, user.password_hash())
            .await?
        {
            return Err(ApplicationError::InvalidCredentials);
        }

        let now = OffsetDateTime::now_utc();
        let access_expires_at = now + self.access_token_ttl;
        let refresh_expires_at = now + self.refresh_token_ttl;

        let session_id = Uuid::now_v7();
        let refresh_token =
            self.generate_refresh_token(user.id(), session_id, refresh_expires_at)?;
        let token_hash = hash_token(&refresh_token);
        let mut session = RefreshSession::rehydrate(
            session_id.into(),
            user.id(),
            token_hash,
            refresh_expires_at,
            None,
            now,
        );

        uow.save_session(&session).await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.publisher
                .publish_to_outbox(tx, session.take_events())
                .await?;
        }

        let access_token = self.generate_access_token(user.id(), session_id, access_expires_at)?;

        Ok(AuthTokens {
            access_token,
            refresh_token,
            access_expires_at: access_expires_at
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default(),
            refresh_expires_at: refresh_expires_at
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default(),
            session_id: session_id.to_string(),
        })
    }

    /// Refresh token using UnitOfWork for atomic revoke + create
    pub async fn refresh_token_with_uow(
        &self,
        input: RefreshInput,
        uow: &mut TypedUnitOfWork,
    ) -> Result<AuthTokens, ApplicationError> {
        let cmd = RefreshToken::try_from_input(input)?;
        let mut session = uow
            .find_session_by_id(&cmd.session_id)
            .await?
            .ok_or(ApplicationError::SessionNotFound)?;

        if !session.is_active(OffsetDateTime::now_utc()) {
            return Err(ApplicationError::SessionExpired);
        }

        let provided_hash = hash_token(&cmd.refresh_token);
        if session.token_hash().as_ref() != provided_hash.as_ref() {
            return Err(ApplicationError::InvalidToken);
        }

        let user_id = session.user_id();
        let now = OffsetDateTime::now_utc();
        let access_expires_at = now + self.access_token_ttl;
        let refresh_expires_at = now + self.refresh_token_ttl;

        // Revoke the old session
        session.revoke(now)?;
        uow.save_session(&session).await?;

        let new_session_id = Uuid::now_v7();
        let new_refresh_token =
            self.generate_refresh_token(user_id, new_session_id, refresh_expires_at)?;
        let new_token_hash = hash_token(&new_refresh_token);

        let mut new_session = RefreshSession::rehydrate(
            new_session_id.into(),
            user_id,
            new_token_hash,
            refresh_expires_at,
            None,
            now,
        );

        uow.save_session(&new_session).await?;

        // Collect events from both sessions
        let mut all_events = session.take_events();
        all_events.append(&mut new_session.take_events());

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.publisher.publish_to_outbox(tx, all_events).await?;
        }

        let access_token =
            self.generate_access_token(user_id, new_session_id, access_expires_at)?;

        Ok(AuthTokens {
            access_token,
            refresh_token: new_refresh_token,
            access_expires_at: access_expires_at
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default(),
            refresh_expires_at: refresh_expires_at
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default(),
            session_id: new_session_id.to_string(),
        })
    }

    /// Logout using UnitOfWork for atomic revoke + event publishing
    pub async fn logout_with_uow(
        &self,
        input: RevokeInput,
        uow: &mut TypedUnitOfWork,
    ) -> Result<(), ApplicationError> {
        let cmd = RevokeSession::try_from_input(input)?;
        let mut session = uow
            .find_session_by_id(&cmd.session_id)
            .await?
            .ok_or(ApplicationError::SessionNotFound)?;

        session.revoke(OffsetDateTime::now_utc())?;
        uow.save_session(&session).await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.publisher
                .publish_to_outbox(tx, session.take_events())
                .await?;
        }

        Ok(())
    }
}

pub fn verify_access_token(
    token: &str,
    keys: &PasetoKeys,
) -> Result<AccessTokenClaims, ApplicationError> {
    let json_value = PasetoParser::<V4, Local>::default()
        .parse(token, &keys.symmetric_key)
        .map_err(|_| ApplicationError::InvalidToken)?;

    // Validate issuer
    let issuer = json_value.get("iss").and_then(|v| v.as_str()).unwrap_or("");
    if issuer != "dividex" {
        return Err(ApplicationError::InvalidToken);
    }

    // Validate audience
    let aud = json_value.get("aud").and_then(|v| v.as_str()).unwrap_or("");
    if aud != "dividex-api" {
        return Err(ApplicationError::InvalidToken);
    }

    // Parse claims
    let user_id = json_value
        .get("sub")
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<UserId>().ok())
        .ok_or(ApplicationError::InvalidToken)?;

    let session_id = json_value
        .get("jti")
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(ApplicationError::InvalidToken)?;

    let expires_at = json_value
        .get("exp")
        .and_then(|v| v.as_str())
        .and_then(|s| OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).ok())
        .ok_or(ApplicationError::InvalidToken)?;

    if expires_at < OffsetDateTime::now_utc() {
        return Err(ApplicationError::SessionExpired);
    }

    Ok(AccessTokenClaims {
        user_id,
        session_id,
        expires_at,
    })
}

pub fn verify_refresh_token(
    token: &str,
    keys: &PasetoKeys,
) -> Result<RefreshTokenClaims, ApplicationError> {
    let json_value = PasetoParser::<V4, Local>::default()
        .parse(token, &keys.symmetric_key)
        .map_err(|_| ApplicationError::InvalidToken)?;

    // Validate issuer
    let issuer = json_value.get("iss").and_then(|v| v.as_str()).unwrap_or("");
    if issuer != "dividex" {
        return Err(ApplicationError::InvalidToken);
    }

    // Validate audience
    let aud = json_value.get("aud").and_then(|v| v.as_str()).unwrap_or("");
    if aud != "dividex-api" {
        return Err(ApplicationError::InvalidToken);
    }

    // Validate token type
    let token_type = json_value
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if token_type != "refresh" {
        return Err(ApplicationError::InvalidToken);
    }

    // Parse claims
    let user_id = json_value
        .get("sub")
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<UserId>().ok())
        .ok_or(ApplicationError::InvalidToken)?;

    let session_id = json_value
        .get("jti")
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(ApplicationError::InvalidToken)?;

    let expires_at = json_value
        .get("exp")
        .and_then(|v| v.as_str())
        .and_then(|s| OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).ok())
        .ok_or(ApplicationError::InvalidToken)?;

    if expires_at < OffsetDateTime::now_utc() {
        return Err(ApplicationError::SessionExpired);
    }

    Ok(RefreshTokenClaims {
        user_id,
        session_id,
        expires_at,
    })
}

#[derive(Debug, Clone)]
pub struct AccessTokenClaims {
    pub user_id: UserId,
    pub session_id: Uuid,
    pub expires_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct RefreshTokenClaims {
    pub user_id: UserId,
    pub session_id: Uuid,
    pub expires_at: OffsetDateTime,
}
