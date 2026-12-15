use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::super::errors::BillSplitIdError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[sqlx(transparent)]
pub struct BillSplitId(Uuid);

impl Default for BillSplitId {
    fn default() -> Self {
        Self(Uuid::now_v7())
    }
}

impl From<Uuid> for BillSplitId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl From<BillSplitId> for Uuid {
    fn from(split_id: BillSplitId) -> Self {
        split_id.0
    }
}

impl fmt::Display for BillSplitId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for BillSplitId {
    type Err = BillSplitIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::from_str(s)
            .map(Self)
            .map_err(BillSplitIdError::InvalidUuid)
    }
}

impl TryFrom<&str> for BillSplitId {
    type Error = BillSplitIdError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_str(value)
    }
}

impl TryFrom<String> for BillSplitId {
    type Error = BillSplitIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::from_str(&value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bill_split_id_roundtrips_via_from_and_from_str() {
        let id = BillSplitId::default();
        let raw: Uuid = id.into();
        assert_eq!(BillSplitId::from(raw), id);
        assert_eq!(id.to_string().parse::<BillSplitId>().unwrap(), id);
    }

    #[test]
    fn bill_split_id_from_invalid_uuid_fails() {
        assert!(BillSplitId::from_str("not-a-uuid").is_err());
    }
}
