//! Unit tests for Valkey event publisher
//!
//! Tests use a real Valkey instance via testcontainers.

use backend::modules::identity::application::ports::EventPublisher;
use backend::modules::identity::domain::{DomainEvent, Email, PasswordHash, Role, UserId};
use backend::modules::identity::infrastructure::messaging::ValkeyEventPublisherBuilder;
use testcontainers::{
    ContainerAsync, GenericImage, ImageExt, core::ContainerPort, runners::AsyncRunner,
};

async fn start_valkey() -> (ContainerAsync<GenericImage>, String) {
    let valkey = GenericImage::new("valkey/valkey", "9.2.2-alpine")
        .with_exposed_port(ContainerPort::Tcp(6379))
        .with_env_var("VALKEY_PASSWORD", "")
        .start()
        .await
        .unwrap();

    let valkey_port = valkey.get_host_port_ipv4(6379).await.unwrap();
    let valkey_url = format!("redis://127.0.0.1:{}", valkey_port);
    (valkey, valkey_url)
}

#[tokio::test]
async fn valkey_publisher_publishes_events() {
    let (_container, valkey_url) = start_valkey().await;

    let publisher = ValkeyEventPublisherBuilder::new(valkey_url, "identity:events")
        .build()
        .await
        .unwrap();

    let user_id = UserId::from(uuid::Uuid::now_v7());
    let email = Email::try_from("test@test.com").unwrap();
    let password_hash = PasswordHash::from("hash".to_string());
    let _user = backend::modules::identity::domain::User::rehydrate(
        user_id,
        email.clone(),
        Role::Member,
        password_hash,
        time::OffsetDateTime::now_utc(),
        time::OffsetDateTime::now_utc(),
    );

    let events = vec![DomainEvent::UserRegistered {
        user_id,
        email,
        role: Role::Member,
    }];

    let result = publisher.publish(events).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn valkey_publisher_handles_multiple_events() {
    let (_container, valkey_url) = start_valkey().await;

    let publisher = ValkeyEventPublisherBuilder::new(valkey_url, "identity:events")
        .build()
        .await
        .unwrap();

    let user_id = UserId::from(uuid::Uuid::now_v7());
    let email = Email::try_from("test@test.com").unwrap();
    let password_hash = PasswordHash::from("hash".to_string());
    let _user = backend::modules::identity::domain::User::rehydrate(
        user_id,
        email.clone(),
        Role::Member,
        password_hash,
        time::OffsetDateTime::now_utc(),
        time::OffsetDateTime::now_utc(),
    );

    let events = vec![
        DomainEvent::UserRegistered {
            user_id,
            email: email.clone(),
            role: Role::Member,
        },
        DomainEvent::RefreshSessionIssued {
            session_id: backend::modules::identity::domain::SessionId::from(uuid::Uuid::now_v7()),
            user_id,
            expires_at: time::OffsetDateTime::now_utc() + time::Duration::days(7),
        },
    ];

    let result = publisher.publish(events).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn valkey_publisher_empty_events() {
    let (_container, valkey_url) = start_valkey().await;

    let publisher = ValkeyEventPublisherBuilder::new(valkey_url, "identity:events")
        .build()
        .await
        .unwrap();

    let result = publisher.publish(vec![]).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn valkey_publisher_retry_on_failure() {
    // Test with unreachable Valkey (port 9999 where nothing is listening)
    // Using connect_timeout to fail fast instead of hanging indefinitely
    let result = ValkeyEventPublisherBuilder::new("redis://127.0.0.1:9999", "identity:events")
        .max_retries(2)
        .base_backoff(std::time::Duration::from_millis(10))
        .connect_timeout(std::time::Duration::from_millis(100))
        .build()
        .await;

    // Connection will timeout during build, so we expect an error
    assert!(
        result.is_err(),
        "Expected build to fail with unreachable Valkey"
    );
    match result {
        Err(err) => {
            let err_str = format!("{:?}", err);
            assert!(
                err_str.contains("connection timeout") || err_str.contains("Connection refused")
            );
        }
        Ok(_) => panic!("Expected error"),
    }
}
