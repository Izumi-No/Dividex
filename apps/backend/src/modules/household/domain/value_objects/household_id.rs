use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sqlx::Type;
use uuid::Uuid;

use super::super::errors::HouseholdIdError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[sqlx(transparent)]
pub struct HouseholdId(Uuid);

impl Default for HouseholdId {
    fn default() -> Self {
        Self(Uuid::now_v7())
    }
}

impl From<Uuid> for HouseholdId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl From<HouseholdId> for Uuid {
    fn from(household_id: HouseholdId) -> Self {
        household_id.0
    }
}

impl fmt::Display for HouseholdId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for HouseholdId {
    type Err = HouseholdIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Uuid::from_str(s)
            .map(Self)
            .map_err(HouseholdIdError::InvalidUuid)
    }
}

impl TryFrom<&str> for HouseholdId {
    type Error = HouseholdIdError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_str(value)
    }
}

impl TryFrom<String> for HouseholdId {
    type Error = HouseholdIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::from_str(&value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn household_id_roundtrips_via_from_and_from_str() {
        let id = HouseholdId::default();
        let raw: Uuid = id.into();
        assert_eq!(HouseholdId::from(raw), id);
        assert_eq!(id.to_string().parse::<HouseholdId>().unwrap(), id);
    }

    #[test]
    fn household_id_from_invalid_uuid_fails() {
        assert!(HouseholdId::from_str("not-a-uuid").is_err());
    }
}
