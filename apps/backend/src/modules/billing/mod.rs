pub mod application;
pub mod domain;
pub mod infrastructure;

pub use application::{
    ApplicationError, BillCommandHandler, BillQueryHandler, BillTypeHandler, ConfirmBillCommand,
    CreateBillCommand, CreateBillFromOCRCommand, CreateBillFromOCRInput, CreateBillInput,
    CreateBillItemInput, CreateBillSplitInput, CreateBillTypeCommand, CreateBillTypeInput,
    OcrInputSource, SettleBillCommand, UpdateBillSplitInput, UpdateBillSplitsCommand,
    UpdateBillTypeCommand,
};
pub use domain::{
    Bill, BillCategory, BillFilter, BillItem, BillItemSplit, BillRepository, BillRepositoryError,
    BillSplit, BillStatus, BillType, BillTypeItem, BillTypeRepository, BillWithRelations,
    BillingError, BlameInfo, CategorySpendingDto, DomainEvent, EnhancedOcrResult,
    EnhancedOcrService, InsertionSource, ItemCategory, NemotronVisionClient, OcrCache, OcrError,
    OcrItem, OcrMetadata, OcrResult, OcrService, RecurrenceFrequency, RecurrenceRule,
    SplitCalculator, SplitMethod, UserBalanceDto,
};
pub use infrastructure::{
    EnhancedOcrConfig, EnhancedOcrServiceImpl, NemotronVisionClientImpl, SqlxBillRepository,
    TesseractOcrService, ValkeyEventPublisher, ValkeyOcrCache, billing_routes,
};
