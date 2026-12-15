use std::fmt;

use super::super::errors::PasswordError;

#[derive(Clone, PartialEq, Eq)]
pub struct PlainPassword(String);

impl PlainPassword {
    pub const MIN_LEN: usize = 8;
}

impl PlainPassword {
    fn validate(value: &str) -> Result<(), PasswordError> {
        if value.is_empty() {
            return Err(PasswordError::Empty);
        }
        if value.chars().count() < Self::MIN_LEN {
            return Err(PasswordError::TooShort { min: Self::MIN_LEN });
        }
        Ok(())
    }
}

impl TryFrom<String> for PlainPassword {
    type Error = PasswordError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::validate(&value)?;
        Ok(Self(value))
    }
}

impl TryFrom<&str> for PlainPassword {
    type Error = PasswordError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::try_from(value.to_owned())
    }
}

impl AsRef<str> for PlainPassword {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PlainPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PlainPassword([REDACTED])")
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct PasswordHash(String);

impl From<String> for PasswordHash {
    fn from(phc: String) -> Self {
        Self(phc)
    }
}

impl From<&str> for PasswordHash {
    fn from(phc: &str) -> Self {
        Self(phc.to_owned())
    }
}

impl AsRef<str> for PasswordHash {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PasswordHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PasswordHash([REDACTED])")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_debug_is_redacted() {
        let pw = PlainPassword::try_from("segredo123").unwrap();
        assert_eq!(format!("{pw:?}"), "PlainPassword([REDACTED])");
    }

    #[test]
    fn password_rejects_too_short() {
        assert!(matches!(
            PlainPassword::try_from("curta"),
            Err(PasswordError::TooShort { min: 8 })
        ));
    }

    #[test]
    fn password_rejects_empty() {
        assert!(matches!(
            PlainPassword::try_from(""),
            Err(PasswordError::Empty)
        ));
    }

    #[test]
    fn password_accepts_valid() {
        let pw = PlainPassword::try_from("valida123").unwrap();
        assert_eq!(pw.as_ref(), "valida123");
    }

    #[test]
    fn password_hash_debug_is_redacted() {
        let hash = PasswordHash::from("$argon2id$hash".to_owned());
        assert_eq!(format!("{hash:?}"), "PasswordHash([REDACTED])");
    }
}
