use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::super::errors::BillTypeIdError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[sqlx(transparent)]
pub struct BillTypeId(Uuid);

impl Default for BillTypeId {
    fn default() -> Self {
        Self(Uuid::now_v7())
    }
}

impl From<Uuid> for BillTypeId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl From<BillTypeId> for Uuid {
    fn from(bill_type_id: BillTypeId) -> Self {
        bill_type_id.0
    }
}

impl fmt::Display for BillTypeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for BillTypeId {
    type Err = BillTypeIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::from_str(s)
            .map(Self)
            .map_err(BillTypeIdError::InvalidUuid)
    }
}

impl TryFrom<&str> for BillTypeId {
    type Error = BillTypeIdError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_str(value)
    }
}

impl TryFrom<String> for BillTypeId {
    type Error = BillTypeIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::from_str(&value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bill_type_id_roundtrips_via_from_and_from_str() {
        let id = BillTypeId::default();
        let raw: Uuid = id.into();
        assert_eq!(BillTypeId::from(raw), id);
        assert_eq!(id.to_string().parse::<BillTypeId>().unwrap(), id);
    }

    #[test]
    fn bill_type_id_from_invalid_uuid_fails() {
        assert!(BillTypeId::from_str("not-a-uuid").is_err());
    }
}
