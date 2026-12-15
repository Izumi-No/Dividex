use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sqlx::Type;
use uuid::Uuid;

use super::super::errors::BillItemSplitIdError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(transparent)]
pub struct BillItemSplitId(Uuid);

impl Default for BillItemSplitId {
    fn default() -> Self {
        Self(Uuid::now_v7())
    }
}

impl From<Uuid> for BillItemSplitId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl From<BillItemSplitId> for Uuid {
    fn from(item_split_id: BillItemSplitId) -> Self {
        item_split_id.0
    }
}

impl fmt::Display for BillItemSplitId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for BillItemSplitId {
    type Err = BillItemSplitIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::from_str(s)
            .map(Self)
            .map_err(BillItemSplitIdError::InvalidUuid)
    }
}

impl TryFrom<&str> for BillItemSplitId {
    type Error = BillItemSplitIdError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_str(value)
    }
}

impl TryFrom<String> for BillItemSplitId {
    type Error = BillItemSplitIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::from_str(&value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bill_item_split_id_roundtrips_via_from_and_from_str() {
        let id = BillItemSplitId::default();
        let raw: Uuid = id.into();
        assert_eq!(BillItemSplitId::from(raw), id);
        assert_eq!(id.to_string().parse::<BillItemSplitId>().unwrap(), id);
    }

    #[test]
    fn bill_item_split_id_from_invalid_uuid_fails() {
        assert!(BillItemSplitId::from_str("not-a-uuid").is_err());
    }
}
