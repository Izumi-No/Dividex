use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum BillCategory {
    UtilityWater,
    UtilityElectricity,
    UtilityPipedGas,
    Market,
    Fuel,
    Provisions,
    TaxIPTU,
    TaxOther,
    GasCanister,
    Other,
}

impl BillCategory {
    pub fn is_utility(&self) -> bool {
        matches!(
            self,
            Self::UtilityWater | Self::UtilityElectricity | Self::UtilityPipedGas
        )
    }

    pub fn is_item_splittable(&self) -> bool {
        matches!(self, Self::Market | Self::Provisions)
    }

    pub fn default_split_method(&self) -> SplitMethod {
        match self {
            Self::UtilityWater | Self::UtilityElectricity | Self::UtilityPipedGas => {
                SplitMethod::Proportional
            }
            Self::Market | Self::Provisions => SplitMethod::PerItem,
            Self::Fuel => SplitMethod::Proportional,
            Self::TaxIPTU | Self::TaxOther => SplitMethod::Equal,
            Self::GasCanister => SplitMethod::Equal,
            Self::Other => SplitMethod::Proportional,
        }
    }
}

impl std::fmt::Display for BillCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::UtilityWater => "UtilityWater",
            Self::UtilityElectricity => "UtilityElectricity",
            Self::UtilityPipedGas => "UtilityPipedGas",
            Self::Market => "Market",
            Self::Fuel => "Fuel",
            Self::Provisions => "Provisions",
            Self::TaxIPTU => "TaxIPTU",
            Self::TaxOther => "TaxOther",
            Self::GasCanister => "GasCanister",
            Self::Other => "Other",
        };
        f.write_str(s)
    }
}

impl std::str::FromStr for BillCategory {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "UtilityWater" => Ok(Self::UtilityWater),
            "UtilityElectricity" => Ok(Self::UtilityElectricity),
            "UtilityPipedGas" => Ok(Self::UtilityPipedGas),
            "Market" => Ok(Self::Market),
            "Fuel" => Ok(Self::Fuel),
            "Provisions" => Ok(Self::Provisions),
            "TaxIPTU" => Ok(Self::TaxIPTU),
            "TaxOther" => Ok(Self::TaxOther),
            "GasCanister" => Ok(Self::GasCanister),
            "Other" => Ok(Self::Other),
            _ => Err(format!("Invalid BillCategory: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum SplitMethod {
    Equal,
    Proportional,
    PerItem,
    Custom,
}

impl std::fmt::Display for SplitMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Equal => "Equal",
            Self::Proportional => "Proportional",
            Self::PerItem => "PerItem",
            Self::Custom => "Custom",
        };
        f.write_str(s)
    }
}

impl std::str::FromStr for SplitMethod {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Equal" => Ok(Self::Equal),
            "Proportional" => Ok(Self::Proportional),
            "PerItem" => Ok(Self::PerItem),
            "Custom" => Ok(Self::Custom),
            _ => Err(format!("Invalid SplitMethod: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum BillStatus {
    Draft,
    Confirmed,
    Settled,
}

impl BillStatus {
    pub fn can_transition_to(&self, new: BillStatus) -> bool {
        matches!(
            (self, new),
            (BillStatus::Draft, BillStatus::Confirmed)
                | (BillStatus::Confirmed, BillStatus::Settled)
        )
    }
}

impl std::fmt::Display for BillStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Draft => "Draft",
            Self::Confirmed => "Confirmed",
            Self::Settled => "Settled",
        };
        f.write_str(s)
    }
}

impl std::str::FromStr for BillStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Draft" => Ok(Self::Draft),
            "Confirmed" => Ok(Self::Confirmed),
            "Settled" => Ok(Self::Settled),
            _ => Err(format!("Invalid BillStatus: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum ItemCategory {
    Food,
    Beverage,
    Cleaning,
    Hygiene,
    Fuel,
    Medicine,
    Pet,
    Baby,
    Other,
}

impl std::fmt::Display for ItemCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Food => "Food",
            Self::Beverage => "Beverage",
            Self::Cleaning => "Cleaning",
            Self::Hygiene => "Hygiene",
            Self::Fuel => "Fuel",
            Self::Medicine => "Medicine",
            Self::Pet => "Pet",
            Self::Baby => "Baby",
            Self::Other => "Other",
        };
        f.write_str(s)
    }
}

impl std::str::FromStr for ItemCategory {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Food" => Ok(Self::Food),
            "Beverage" => Ok(Self::Beverage),
            "Cleaning" => Ok(Self::Cleaning),
            "Hygiene" => Ok(Self::Hygiene),
            "Fuel" => Ok(Self::Fuel),
            "Medicine" => Ok(Self::Medicine),
            "Pet" => Ok(Self::Pet),
            "Baby" => Ok(Self::Baby),
            "Other" => Ok(Self::Other),
            _ => Err(format!("Invalid ItemCategory: {}", s)),
        }
    }
}
