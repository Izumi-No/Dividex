pub mod persistence;
pub mod external;
pub mod messaging;
pub mod api;

pub use persistence::{SqlxBillRepository, BillingUnitOfWork, BillingUnitOfWorkFactory};
pub use external::ocr::{TesseractOcrService, NemotronVisionClientImpl, ValkeyOcrCache};
pub use external::enhanced_ocr::{EnhancedOcrServiceImpl, EnhancedOcrConfig};
pub use messaging::{ValkeyEventPublisher, TransactionalEventPublisher, OutboxEventPublisher};
pub use api::routes::billing_routes;