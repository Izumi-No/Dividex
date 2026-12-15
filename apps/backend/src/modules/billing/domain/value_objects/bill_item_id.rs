use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::super::errors::BillItemIdError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[sqlx(transparent)]
pub struct BillItemId(Uuid);

impl Default for BillItemId {
    fn default() -> Self {
        Self(Uuid::now_v7())
    }
}

impl From<Uuid> for BillItemId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl From<BillItemId> for Uuid {
    fn from(item_id: BillItemId) -> Self {
        item_id.0
    }
}

impl fmt::Display for BillItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for BillItemId {
    type Err = BillItemIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::from_str(s)
            .map(Self)
            .map_err(BillItemIdError::InvalidUuid)
    }
}

impl TryFrom<&str> for BillItemId {
    type Error = BillItemIdError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_str(value)
    }
}

impl TryFrom<String> for BillItemId {
    type Error = BillItemIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::from_str(&value)
    }
}

impl BillItemId {
    pub fn nil() -> Self {
        Self(Uuid::nil())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bill_item_id_roundtrips_via_from_and_from_str() {
        let id = BillItemId::default();
        let raw: Uuid = id.into();
        assert_eq!(BillItemId::from(raw), id);
        assert_eq!(id.to_string().parse::<BillItemId>().unwrap(), id);
    }

    #[test]
    fn bill_item_id_from_invalid_uuid_fails() {
        assert!(BillItemId::from_str("not-a-uuid").is_err());
    }
}
