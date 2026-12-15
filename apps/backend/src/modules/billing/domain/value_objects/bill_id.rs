use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::super::errors::BillIdError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[sqlx(transparent)]
pub struct BillId(Uuid);

impl Default for BillId {
    fn default() -> Self {
        Self(Uuid::now_v7())
    }
}

impl From<Uuid> for BillId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl From<BillId> for Uuid {
    fn from(bill_id: BillId) -> Self {
        bill_id.0
    }
}

impl fmt::Display for BillId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for BillId {
    type Err = BillIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::from_str(s)
            .map(Self)
            .map_err(BillIdError::InvalidUuid)
    }
}

impl TryFrom<&str> for BillId {
    type Error = BillIdError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_str(value)
    }
}

impl TryFrom<String> for BillId {
    type Error = BillIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::from_str(&value)
    }
}

impl BillId {
    pub fn nil() -> Self {
        Self(Uuid::nil())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bill_id_roundtrips_via_from_and_from_str() {
        let id = BillId::default();
        let raw: Uuid = id.into();
        assert_eq!(BillId::from(raw), id);
        assert_eq!(id.to_string().parse::<BillId>().unwrap(), id);
    }

    #[test]
    fn bill_id_from_invalid_uuid_fails() {
        assert!(BillId::from_str("not-a-uuid").is_err());
    }
}
