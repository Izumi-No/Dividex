pub mod value_objects;
pub mod entities;
pub mod aggregates;
pub mod events;
pub mod errors;
pub mod repositories;
pub mod services;

pub use value_objects::{BillCategory, SplitMethod, BillStatus, ItemCategory, BlameInfo, InsertionSource, OcrMetadata, OcrResult, OcrItem};
pub use entities::{BillItem, BillItemSplit, BillSplit};
pub use aggregates::{Bill, BillType, RecurrenceRule, RecurrenceFrequency, BillTypeItem};
pub use events::DomainEvent;
pub use errors::{BillingError};
pub use repositories::{BillRepository, BillTypeRepository, BillRepositoryError, BillFilter, BillWithRelations, UserBalanceDto, CategorySpendingDto};
pub use services::{SplitCalculator, OcrService, OcrError, EnhancedOcrService, EnhancedOcrResult, NemotronVisionClient, OcrCache};