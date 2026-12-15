//! Unit tests for infrastructure components

use backend::modules::identity::infrastructure::security::Argon2PasswordHasher;
use backend::modules::identity::application::ports::PasswordHasher;
use backend::modules::identity::domain::PlainPassword;

#[tokio::test]
async fn argon2_hasher_hashes_and_verifies() {
    let hasher = Argon2PasswordHasher::new();
    let password = PlainPassword::try_from("password123").unwrap();

    let hash = hasher.hash(&password).await.unwrap();
    
    // Verify correct password
    let valid = hasher.verify(&password, &hash).await.unwrap();
    assert!(valid);

    // Verify wrong password
    let wrong_password = PlainPassword::try_from("wrongpassword").unwrap();
    let invalid = hasher.verify(&wrong_password, &hash).await.unwrap();
    assert!(!invalid);
}

#[tokio::test]
async fn argon2_hasher_produces_different_hashes() {
    let hasher = Argon2PasswordHasher::new();
    let password = PlainPassword::try_from("password123").unwrap();

    let hash1 = hasher.hash(&password).await.unwrap();
    let hash2 = hasher.hash(&password).await.unwrap();

    // Each hash should be different due to salt
    assert_ne!(hash1.as_ref(), hash2.as_ref());

    // But both should verify
    assert!(hasher.verify(&password, &hash1).await.unwrap());
    assert!(hasher.verify(&password, &hash2).await.unwrap());
}

#[tokio::test]
async fn argon2_hasher_uses_correct_algorithm() {
    let hasher = Argon2PasswordHasher::new();
    let password = PlainPassword::try_from("password123").unwrap();

    let hash = hasher.hash(&password).await.unwrap();
    let hash_str = hash.as_ref();

    // Should be Argon2id
    assert!(hash_str.starts_with("$argon2id$"));
    // Should have version, memory, time, parallelism params
    assert!(hash_str.contains("v=19"));
    assert!(hash_str.contains("m="));
    assert!(hash_str.contains("t="));
    assert!(hash_str.contains("p="));
}