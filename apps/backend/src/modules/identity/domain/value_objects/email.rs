use std::borrow::Borrow;
use std::fmt;
use std::str::FromStr;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::super::errors::EmailError;

static EMAIL_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[^\s@]+@[^\s@]+\.[^\s@]+$").expect("Failed to compile email regex")
});

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Email(String);

impl Email {
    fn validate(normalized: &str) -> Result<(), EmailError> {
        let Some((_, domain)) = normalized.split_once('@') else {
            return Err(EmailError::InvalidFormat);
        };

        if !EMAIL_REGEX.is_match(normalized) {
            return Err(EmailError::InvalidFormat);
        }

        if domain.starts_with('.') {
            return Err(EmailError::DomainStartsWithDot);
        }

        if domain.ends_with('.') {
            return Err(EmailError::DomainEndsWithDot);
        }

        if domain.contains("..") {
            return Err(EmailError::DomainConsecutiveDots);
        }

        Ok(())
    }
}

impl TryFrom<String> for Email {
    type Error = EmailError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let normalized = value.trim().to_ascii_lowercase();
        Self::validate(&normalized)?;
        Ok(Self(normalized))
    }
}

impl TryFrom<&str> for Email {
    type Error = EmailError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::try_from(value.to_owned())
    }
}

impl FromStr for Email {
    type Err = EmailError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s)
    }
}

impl AsRef<str> for Email {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for Email {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Email {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl PartialEq<&str> for Email {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn email_normalizes_and_validates() {
        let email: Email = "  Ana@Exemplo.COM ".parse().unwrap();
        assert_eq!(email.as_ref(), "ana@exemplo.com");
        assert_eq!(email, "ana@exemplo.com");

        let mut set = HashSet::new();
        set.insert(email);
        assert!(set.contains("ana@exemplo.com"));
    }

    #[test]
    fn email_rejects_invalid_formats() {
        // These fail regex first (requires char between @ and ., and after last .)
        assert!(matches!(
            Email::try_from("ana@.com"),
            Err(EmailError::InvalidFormat)
        ));
        assert!(matches!(
            Email::try_from("ana@dominio."),
            Err(EmailError::InvalidFormat)
        ));
        // This passes regex but fails domain check
        assert!(matches!(
            Email::try_from("ana@a..b.com"),
            Err(EmailError::DomainConsecutiveDots)
        ));
        assert!(matches!(
            Email::try_from("invalid"),
            Err(EmailError::InvalidFormat)
        ));
        assert!(matches!(
            Email::try_from("@dominio.com"),
            Err(EmailError::InvalidFormat)
        ));
        assert!(matches!(
            Email::try_from("ana@"),
            Err(EmailError::InvalidFormat)
        ));
    }
}
