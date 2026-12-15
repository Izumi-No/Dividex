pub mod aggregates;
pub mod entities;
pub mod errors;
pub mod events;
pub mod repositories;
pub mod services;
pub mod value_objects;

pub use aggregates::{Bill, BillType, BillTypeItem, RecurrenceFrequency, RecurrenceRule};
pub use entities::{BillItem, BillItemSplit, BillSplit};
pub use errors::BillingError;
pub use events::DomainEvent;
pub use repositories::{
    BillFilter, BillRepository, BillRepositoryError, BillTypeRepository, BillWithRelations,
    CategorySpendingDto, UserBalanceDto,
};
pub use services::{
    EnhancedOcrResult, EnhancedOcrService, NemotronVisionClient, OcrCache, OcrError, OcrService,
    SplitCalculator,
};
pub use value_objects::{
    BillCategory, BillStatus, BlameInfo, InsertionSource, ItemCategory, OcrItem, OcrMetadata,
    OcrResult, SplitMethod,
};
