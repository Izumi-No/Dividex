pub mod domain;
pub mod application;
pub mod infrastructure;

pub use domain::{
    BillCategory, SplitMethod, BillStatus, ItemCategory,
    BlameInfo, InsertionSource, OcrMetadata, OcrResult, OcrItem,
    BillItem, BillItemSplit, BillSplit,
    Bill, BillType, RecurrenceRule, RecurrenceFrequency, BillTypeItem,
    DomainEvent,
    BillingError,
    BillRepository, BillTypeRepository, BillRepositoryError, BillFilter, BillWithRelations, UserBalanceDto, CategorySpendingDto,
    SplitCalculator, OcrService, OcrError, EnhancedOcrService, EnhancedOcrResult, NemotronVisionClient, OcrCache,
};
pub use application::{
    CreateBillCommand, CreateBillInput, CreateBillItemInput, CreateBillSplitInput,
    CreateBillFromOCRCommand, CreateBillFromOCRInput, OcrInputSource,
    ConfirmBillCommand, SettleBillCommand, UpdateBillSplitsCommand, UpdateBillSplitInput,
    CreateBillTypeCommand, CreateBillTypeInput, UpdateBillTypeCommand,
    BillCommandHandler, BillQueryHandler, BillTypeHandler,
    ApplicationError,
};
pub use infrastructure::{
    SqlxBillRepository,
    TesseractOcrService, NemotronVisionClientImpl, ValkeyOcrCache,
    EnhancedOcrServiceImpl, EnhancedOcrConfig,
    ValkeyEventPublisher,
    billing_routes,
};