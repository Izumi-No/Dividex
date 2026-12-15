//! Property-based tests for domain value objects
//!
//! Uses proptest to validate invariants and edge cases.

use backend::modules::identity::domain::{Email, PasswordHash, PlainPassword, RefreshTokenHash};
use proptest::prelude::*;
use proptest::strategy::Strategy;

fn valid_email_strategy() -> impl Strategy<Value = String> {
    // Generate emails that match the regex: ^[^\s@]+@[^\s@]+\.[^\s@]+$
    // and don't have domain starting/ending with . or containing ..
    let local_part = "[a-zA-Z0-9._%+-]{1,64}";
    let domain_label = "[a-zA-Z0-9-]{1,63}";
    proptest::collection::vec(local_part, 1..2).prop_flat_map(move |local_parts| {
        let local = local_parts.join("");
        proptest::collection::vec(domain_label, 2..4).prop_map(move |domain_parts| {
            let domain = domain_parts.join(".");
            format!("{}@{}", local, domain)
        })
    })
}

fn invalid_email_strategy() -> impl Strategy<Value = String> {
    prop_oneof![
        // No @
        proptest::collection::vec("[a-zA-Z0-9._%+-]{1,64}", 1..2).prop_map(|parts| parts.join("")),
        // Empty local part
        prop::strategy::Just("@example.com".to_string()),
        // Empty domain
        prop::strategy::Just("test@".to_string()),
        // Domain starts with dot
        prop::strategy::Just("test@.example.com".to_string()),
        // Domain ends with dot
        prop::strategy::Just("test@example.com.".to_string()),
        // Domain has consecutive dots
        prop::strategy::Just("test@example..com".to_string()),
        // Contains whitespace
        prop::strategy::Just("test @example.com".to_string()),
        prop::strategy::Just("test@exam ple.com".to_string()),
    ]
}

#[test]
fn email_normalizes_and_validates() {
    proptest!(|(s in valid_email_strategy())| {
        let result = Email::try_from(s.as_str());
        prop_assert!(result.is_ok(), "Valid email '{}' should be accepted", s);
        let email = result.unwrap();
        prop_assert_eq!(email.as_ref(), s.to_lowercase(), "Email should be normalized to lowercase");
    });
}

#[test]
fn email_rejects_invalid_formats() {
    proptest!(|(s in invalid_email_strategy())| {
        let result = Email::try_from(s.as_str());
        prop_assert!(result.is_err(), "Invalid email '{}' should be rejected", s);
    });
}

#[test]
fn plain_password_validates_length() {
    proptest!(|(s in ".*")| {
        let result = PlainPassword::try_from(s.as_str());

        if s.chars().count() >= 8 && s.chars().count() <= 128 {
            prop_assert!(result.is_ok(), "Password of length {} should be accepted", s.chars().count());
        } else {
            prop_assert!(result.is_err(), "Password of length {} should be rejected", s.chars().count());
        }
    });
}

#[test]
fn plain_password_rejects_empty() {
    let result = PlainPassword::try_from("");
    assert!(result.is_err());
}

#[test]
fn plain_password_accepts_long_passwords() {
    // PlainPassword only enforces a minimum length, not a maximum
    // proptest::collection::vec("a", 8..500) generates Vec<String>, we need String
    let long_password_strategy = proptest::collection::vec("a", 8..500).prop_map(|v| v.join(""));

    proptest!(|(s in long_password_strategy)| {
        let result = PlainPassword::try_from(s.as_str());
        prop_assert!(result.is_ok(), "Password of length {} should be accepted", s.chars().count());
    });
}

#[test]
fn password_hash_debug_is_redacted() {
    proptest!(|(hash in "[a-zA-Z0-9+/=]{60,100}")| {
        let pw_hash = PasswordHash::from(hash.clone());
        let debug_str = format!("{:?}", pw_hash);
        // PasswordHash Debug should not expose the actual hash
        prop_assert!(debug_str.contains("REDACTED") || debug_str.contains("***") || debug_str.len() < hash.len());
    });
}

#[test]
fn refresh_token_hash_validates() {
    // Test that empty string fails validation
    let empty = RefreshTokenHash::from("");
    assert!(empty.validate().is_err());

    // Test that non-empty string passes validation
    proptest!(|(s in "[a-zA-Z0-9+/=]{1,100}")| {
        let hash = RefreshTokenHash::from(s);
        assert!(hash.validate().is_ok());
    });
}

#[test]
fn refresh_token_hash_debug_is_redacted() {
    proptest!(|(s in "[a-zA-Z0-9+/=]{60,100}")| {
        let token_hash = RefreshTokenHash::from(s.clone());
        let debug_str = format!("{:?}", token_hash);
        prop_assert!(debug_str.contains("REDACTED") || debug_str.contains("***") || debug_str.len() < s.len());
    });
}
