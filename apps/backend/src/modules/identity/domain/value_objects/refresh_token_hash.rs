use std::fmt;

use super::super::errors::RefreshSessionError;

#[derive(Clone, PartialEq, Eq)]
pub struct RefreshTokenHash(String);

impl From<String> for RefreshTokenHash {
    fn from(hash: String) -> Self {
        Self(hash)
    }
}

impl From<&str> for RefreshTokenHash {
    fn from(hash: &str) -> Self {
        Self(hash.to_owned())
    }
}

impl AsRef<str> for RefreshTokenHash {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for RefreshTokenHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RefreshTokenHash([REDACTED])")
    }
}

impl RefreshTokenHash {
    pub fn validate(&self) -> Result<(), RefreshSessionError> {
        if self.0.is_empty() {
            return Err(RefreshSessionError::InvalidTokenHash);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_token_hash_debug_is_redacted() {
        let hash = RefreshTokenHash::from("sha256:token".to_owned());
        assert_eq!(format!("{hash:?}"), "RefreshTokenHash([REDACTED])");
    }

    #[test]
    fn refresh_token_hash_validates() {
        let hash = RefreshTokenHash::from("sha256:token".to_owned());
        assert!(hash.validate().is_ok());

        let empty = RefreshTokenHash::from("".to_owned());
        assert!(matches!(
            empty.validate(),
            Err(RefreshSessionError::InvalidTokenHash)
        ));
    }
}
