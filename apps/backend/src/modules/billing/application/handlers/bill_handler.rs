use crate::modules::billing::application::commands::{
    ConfirmBillCommand, CreateBillCommand, CreateBillFromOCRCommand, SettleBillCommand,
    UpdateBillSplitsCommand,
};
use crate::modules::billing::application::dtos::output::BillView;
use crate::modules::billing::application::errors::ApplicationError;
use crate::modules::billing::application::ports::{
    BillRepository, BillTypeRepository, EventPublisher, HouseholdRepository, MemberRepository,
    OcrService, TransactionalEventPublisher, UnitOfWork,
};
use crate::modules::billing::domain::aggregates::Bill;
use crate::modules::billing::domain::repositories::{CategorySpendingDto, UserBalanceDto};
use crate::modules::billing::domain::services::SplitCalculator;
use crate::modules::billing::domain::value_objects::{BillId, BillTypeId, BlameInfo};
use crate::modules::household::domain::value_objects::{HouseholdId, MemberId};

/// Trait for BillCommandHandler to enable trait objects
#[async_trait::async_trait]
pub trait BillCommandHandlerTrait: Send + Sync {
    type BillRepo: BillRepository;
    type BillTypeRepo: BillTypeRepository;
    type HouseholdRepo: HouseholdRepository;
    type MemberRepo: MemberRepository;
    type EventPub: EventPublisher;
    type TransactionalEventPub: TransactionalEventPublisher;
    type OcrSvc: OcrService;

    fn bill_repo(&self) -> &Self::BillRepo;
    fn bill_type_repo(&self) -> &Self::BillTypeRepo;
    fn household_repo(&self) -> &Self::HouseholdRepo;
    fn member_repo(&self) -> &Self::MemberRepo;
    fn event_publisher(&self) -> &Self::EventPub;
    fn transactional_event_publisher(&self) -> &Self::TransactionalEventPub;
    fn ocr_service(&self) -> &Self::OcrSvc;

    async fn create_bill(&self, cmd: CreateBillCommand) -> Result<BillView, ApplicationError>;
    async fn create_bill_from_ocr(
        &self,
        cmd: CreateBillFromOCRCommand,
    ) -> Result<BillView, ApplicationError>;
    async fn confirm_bill(&self, cmd: ConfirmBillCommand) -> Result<(), ApplicationError>;
    async fn settle_bill(&self, cmd: SettleBillCommand) -> Result<(), ApplicationError>;
    async fn update_bill_splits(
        &self,
        cmd: UpdateBillSplitsCommand,
    ) -> Result<(), ApplicationError>;

    // UnitOfWork-based methods for outbox pattern
    async fn create_bill_with_uow(
        &self,
        cmd: CreateBillCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<BillView, ApplicationError>;
    async fn create_bill_from_ocr_with_uow(
        &self,
        cmd: CreateBillFromOCRCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<BillView, ApplicationError>;
    async fn confirm_bill_with_uow(
        &self,
        cmd: ConfirmBillCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError>;
    async fn settle_bill_with_uow(
        &self,
        cmd: SettleBillCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError>;
    async fn update_bill_splits_with_uow(
        &self,
        cmd: UpdateBillSplitsCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError>;
}

/// Trait for BillQueryHandler to enable trait objects
#[async_trait::async_trait]
pub trait BillQueryHandlerTrait: Send + Sync {
    type BillRepo: BillRepository;
    type BillTypeRepo: BillTypeRepository;
    type HouseholdRepo: HouseholdRepository;
    type MemberRepo: MemberRepository;

    fn bill_repo(&self) -> &Self::BillRepo;
    fn bill_type_repo(&self) -> &Self::BillTypeRepo;
    fn household_repo(&self) -> &Self::HouseholdRepo;
    fn member_repo(&self) -> &Self::MemberRepo;

    async fn get_bill(&self, bill_id: BillId) -> Result<BillView, ApplicationError>;
    async fn list_bills(
        &self,
        filter: crate::modules::billing::domain::repositories::BillFilter,
    ) -> Result<Vec<BillView>, ApplicationError>;
    async fn get_monthly_balances(
        &self,
        household_id: HouseholdId,
        month: time::Date,
    ) -> Result<Vec<UserBalanceDto>, ApplicationError>;
    async fn get_spending_by_category(
        &self,
        household_id: HouseholdId,
        period: crate::modules::household::domain::value_objects::Period,
    ) -> Result<Vec<CategorySpendingDto>, ApplicationError>;
}

/// Trait for BillTypeHandler to enable trait objects
#[async_trait::async_trait]
pub trait BillTypeHandlerTrait: Send + Sync {
    type BillTypeRepo: BillTypeRepository;
    type EventPub: EventPublisher;
    type TransactionalEventPub: TransactionalEventPublisher;

    fn bill_type_repo(&self) -> &Self::BillTypeRepo;
    fn event_publisher(&self) -> &Self::EventPub;
    fn transactional_event_publisher(&self) -> &Self::TransactionalEventPub;

    async fn create_bill_type(
        &self,
        cmd: crate::modules::billing::application::commands::CreateBillTypeCommand,
    ) -> Result<crate::modules::billing::application::dtos::BillTypeView, ApplicationError>;
    async fn get_bill_type(
        &self,
        bill_type_id: BillTypeId,
    ) -> Result<crate::modules::billing::application::dtos::BillTypeView, ApplicationError>;
    async fn list_bill_types(
        &self,
        household_id: HouseholdId,
    ) -> Result<Vec<crate::modules::billing::application::dtos::BillTypeView>, ApplicationError>;
    async fn update_bill_type(
        &self,
        cmd: crate::modules::billing::application::commands::UpdateBillTypeCommand,
    ) -> Result<(), ApplicationError>;

    // UnitOfWork-based methods for outbox pattern
    async fn create_bill_type_with_uow(
        &self,
        cmd: crate::modules::billing::application::commands::CreateBillTypeCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<crate::modules::billing::application::dtos::BillTypeView, ApplicationError>;
    async fn update_bill_type_with_uow(
        &self,
        cmd: crate::modules::billing::application::commands::UpdateBillTypeCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError>;
}

pub struct BillCommandHandler<B, BT, H, M, P, T, O>
where
    B: BillRepository,
    BT: BillTypeRepository,
    H: HouseholdRepository,
    M: MemberRepository,
    P: EventPublisher,
    T: TransactionalEventPublisher,
    O: OcrService,
{
    bill_repo: B,
    bill_type_repo: BT,
    household_repo: H,
    member_repo: M,
    event_publisher: P,
    transactional_event_publisher: T,
    ocr_service: O,
}

impl<B, BT, H, M, P, T, O> BillCommandHandler<B, BT, H, M, P, T, O>
where
    B: BillRepository,
    BT: BillTypeRepository,
    H: HouseholdRepository,
    M: MemberRepository,
    P: EventPublisher,
    T: TransactionalEventPublisher,
    O: OcrService,
{
    pub fn new(
        bill_repo: B,
        bill_type_repo: BT,
        household_repo: H,
        member_repo: M,
        event_publisher: P,
        transactional_event_publisher: T,
        ocr_service: O,
    ) -> Self {
        Self {
            bill_repo,
            bill_type_repo,
            household_repo,
            member_repo,
            event_publisher,
            transactional_event_publisher,
            ocr_service,
        }
    }

    pub async fn create_bill(&self, cmd: CreateBillCommand) -> Result<BillView, ApplicationError> {
        // Get household for member validation and split calculation
        let household = self
            .household_repo
            .find_by_id(&cmd.household_id)
            .await?
            .ok_or(ApplicationError::HouseholdNotFound)?;

        // Create bill aggregate
        let mut bill = Bill::create_draft(
            cmd.household_id,
            cmd.bill_type_id,
            cmd.name,
            cmd.category,
            cmd.period,
            cmd.total_amount,
            cmd.notes,
            cmd.created_by,
            Vec::new(), // items will be added
            Vec::new(), // splits will be calculated
        )?;

        // Add items
        for item_cmd in cmd.items {
            let split_method = item_cmd
                .split_method
                .unwrap_or(cmd.category.default_split_method());
            let item = crate::modules::billing::domain::entities::BillItem::new(
                bill.id(),
                item_cmd.description,
                item_cmd.quantity,
                item_cmd.unit_price,
                item_cmd.category,
                split_method,
                serde_json::json!({}),
                BlameInfo::new_manual(cmd.created_by),
            )?;
            bill.items.push(item);
        }

        // Calculate splits if not provided
        let splits = if let Some(splits_input) = cmd.splits {
            splits_input
                .into_iter()
                .map(|s| {
                    crate::modules::billing::domain::entities::BillSplit::new(
                        bill.id(),
                        s.member_id,
                        s.weight,
                        bill.total_amount(),
                        s.is_custom,
                        BlameInfo::new_manual(cmd.created_by),
                    )
                    .unwrap()
                })
                .collect()
        } else {
            SplitCalculator::calculate_bill_splits(
                bill.total_amount(),
                &household,
                bill.split_method(),
                BlameInfo::new_manual(cmd.created_by),
            )?
        };
        bill.splits = splits;

        // Save and publish events
        self.bill_repo.save(&bill).await?;
        self.event_publisher.publish(bill.take_events()).await?;

        Ok(BillView::from(&bill))
    }

    pub async fn create_bill_from_ocr(
        &self,
        cmd: CreateBillFromOCRCommand,
    ) -> Result<BillView, ApplicationError> {
        let household = self
            .household_repo
            .find_by_id(&cmd.household_id)
            .await?
            .ok_or(ApplicationError::HouseholdNotFound)?;

        let mut bill = Bill::create_from_ocr(
            cmd.household_id,
            cmd.ocr_result,
            cmd.created_by,
            &cmd.member_hints,
        )?;

        // Calculate splits using SplitCalculator
        let splits = SplitCalculator::calculate_bill_splits(
            bill.total_amount(),
            &household,
            bill.split_method(),
            BlameInfo::new_manual(cmd.created_by),
        )?;
        bill.splits = splits;

        self.bill_repo.save(&bill).await?;
        self.event_publisher.publish(bill.take_events()).await?;

        Ok(BillView::from(&bill))
    }

    pub async fn confirm_bill(&self, cmd: ConfirmBillCommand) -> Result<(), ApplicationError> {
        let mut bill = self
            .bill_repo
            .find_by_id(cmd.bill_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;

        bill.confirm(cmd.confirmed_by)?;
        self.bill_repo.save(&bill).await?;
        self.event_publisher.publish(bill.take_events()).await?;

        Ok(())
    }

    pub async fn settle_bill(&self, cmd: SettleBillCommand) -> Result<(), ApplicationError> {
        let mut bill = self
            .bill_repo
            .find_by_id(cmd.bill_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;

        bill.settle(cmd.settled_by)?;
        self.bill_repo.save(&bill).await?;
        self.event_publisher.publish(bill.take_events()).await?;

        Ok(())
    }

    pub async fn update_bill_splits(
        &self,
        cmd: UpdateBillSplitsCommand,
    ) -> Result<(), ApplicationError> {
        let mut bill = self
            .bill_repo
            .find_by_id(cmd.bill_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;

        bill.recalculate_splits(cmd.splits, cmd.blame)?;
        self.bill_repo.save(&bill).await?;
        self.event_publisher.publish(bill.take_events()).await?;

        Ok(())
    }

    /// Resolve the household member bound to an authenticated identity user.
    pub async fn member_id_for_user(
        &self,
        user_id: crate::modules::identity::domain::value_objects::UserId,
    ) -> Result<MemberId, ApplicationError> {
        self.member_repo
            .find_by_user_id(&user_id)
            .await?
            .map(|member| member.id())
            .ok_or(ApplicationError::MemberNotFound)
    }
}

/// UnitOfWork-based methods for atomic operations with outbox pattern
impl<B, BT, H, M, P, T, O> BillCommandHandler<B, BT, H, M, P, T, O>
where
    B: BillRepository,
    BT: BillTypeRepository,
    H: HouseholdRepository,
    M: MemberRepository,
    P: EventPublisher,
    T: TransactionalEventPublisher,
    O: OcrService,
{
    pub async fn create_bill_with_uow(
        &self,
        cmd: CreateBillCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<BillView, ApplicationError> {
        let household =
            crate::modules::household::domain::repositories::HouseholdRepository::find_by_id(
                uow.household_repo().await,
                &cmd.household_id,
            )
            .await?
            .ok_or(ApplicationError::HouseholdNotFound)?;

        let mut bill = Bill::create_draft(
            cmd.household_id,
            cmd.bill_type_id,
            cmd.name,
            cmd.category,
            cmd.period,
            cmd.total_amount,
            cmd.notes,
            cmd.created_by,
            Vec::new(),
            Vec::new(),
        )?;

        for item_cmd in cmd.items {
            let split_method = item_cmd
                .split_method
                .unwrap_or(cmd.category.default_split_method());
            let item = crate::modules::billing::domain::entities::BillItem::new(
                bill.id(),
                item_cmd.description,
                item_cmd.quantity,
                item_cmd.unit_price,
                item_cmd.category,
                split_method,
                serde_json::json!({}),
                BlameInfo::new_manual(cmd.created_by),
            )?;
            bill.items.push(item);
        }

        let splits = if let Some(splits_input) = cmd.splits {
            splits_input
                .into_iter()
                .map(|s| {
                    crate::modules::billing::domain::entities::BillSplit::new(
                        bill.id(),
                        s.member_id,
                        s.weight,
                        bill.total_amount(),
                        s.is_custom,
                        BlameInfo::new_manual(cmd.created_by),
                    )
                    .unwrap()
                })
                .collect()
        } else {
            SplitCalculator::calculate_bill_splits(
                bill.total_amount(),
                &household,
                bill.split_method(),
                BlameInfo::new_manual(cmd.created_by),
            )?
        };
        bill.splits = splits;

        crate::modules::billing::domain::repositories::BillRepository::save(
            uow.bill_repo().await,
            &bill,
        )
        .await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.transactional_event_publisher
                .publish_to_outbox(tx, bill.take_events())
                .await?;
        }

        Ok(BillView::from(&bill))
    }

    pub async fn create_bill_from_ocr_with_uow(
        &self,
        cmd: CreateBillFromOCRCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<BillView, ApplicationError> {
        let household =
            crate::modules::household::domain::repositories::HouseholdRepository::find_by_id(
                uow.household_repo().await,
                &cmd.household_id,
            )
            .await?
            .ok_or(ApplicationError::HouseholdNotFound)?;

        let mut bill = Bill::create_from_ocr(
            cmd.household_id,
            cmd.ocr_result,
            cmd.created_by,
            &cmd.member_hints,
        )?;

        let splits = SplitCalculator::calculate_bill_splits(
            bill.total_amount(),
            &household,
            bill.split_method(),
            BlameInfo::new_manual(cmd.created_by),
        )?;
        bill.splits = splits;

        crate::modules::billing::domain::repositories::BillRepository::save(
            uow.bill_repo().await,
            &bill,
        )
        .await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.transactional_event_publisher
                .publish_to_outbox(tx, bill.take_events())
                .await?;
        }

        Ok(BillView::from(&bill))
    }

    pub async fn confirm_bill_with_uow(
        &self,
        cmd: ConfirmBillCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError> {
        let mut bill = crate::modules::billing::domain::repositories::BillRepository::find_by_id(
            uow.bill_repo().await,
            cmd.bill_id,
        )
        .await?
        .ok_or(ApplicationError::NotFound)?;

        bill.confirm(cmd.confirmed_by)?;
        crate::modules::billing::domain::repositories::BillRepository::save(
            uow.bill_repo().await,
            &bill,
        )
        .await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.transactional_event_publisher
                .publish_to_outbox(tx, bill.take_events())
                .await?;
        }

        Ok(())
    }

    pub async fn settle_bill_with_uow(
        &self,
        cmd: SettleBillCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError> {
        let mut bill = crate::modules::billing::domain::repositories::BillRepository::find_by_id(
            uow.bill_repo().await,
            cmd.bill_id,
        )
        .await?
        .ok_or(ApplicationError::NotFound)?;

        bill.settle(cmd.settled_by)?;
        crate::modules::billing::domain::repositories::BillRepository::save(
            uow.bill_repo().await,
            &bill,
        )
        .await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.transactional_event_publisher
                .publish_to_outbox(tx, bill.take_events())
                .await?;
        }

        Ok(())
    }

    pub async fn update_bill_splits_with_uow(
        &self,
        cmd: UpdateBillSplitsCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError> {
        let mut bill = crate::modules::billing::domain::repositories::BillRepository::find_by_id(
            uow.bill_repo().await,
            cmd.bill_id,
        )
        .await?
        .ok_or(ApplicationError::NotFound)?;

        bill.recalculate_splits(cmd.splits, cmd.blame)?;
        crate::modules::billing::domain::repositories::BillRepository::save(
            uow.bill_repo().await,
            &bill,
        )
        .await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.transactional_event_publisher
                .publish_to_outbox(tx, bill.take_events())
                .await?;
        }

        Ok(())
    }

    /// Legacy method for backward compatibility - publishes events after commit
    /// Deprecated: Use the *_with_uow methods for outbox pattern
    pub async fn publish_events(
        &self,
        events: Vec<crate::modules::billing::domain::events::DomainEvent>,
    ) -> Result<(), ApplicationError> {
        self.event_publisher.publish(events).await?;
        Ok(())
    }
}

pub struct BillQueryHandler<B, BT, H, M>
where
    B: BillRepository,
    BT: BillTypeRepository,
    H: HouseholdRepository,
    M: MemberRepository,
{
    bill_repo: B,
    bill_type_repo: BT,
    household_repo: H,
    member_repo: M,
}

impl<B, BT, H, M> BillQueryHandler<B, BT, H, M>
where
    B: BillRepository,
    BT: BillTypeRepository,
    H: HouseholdRepository,
    M: MemberRepository,
{
    pub fn new(bill_repo: B, bill_type_repo: BT, household_repo: H, member_repo: M) -> Self {
        Self {
            bill_repo,
            bill_type_repo,
            household_repo,
            member_repo,
        }
    }

    pub async fn get_bill(&self, bill_id: BillId) -> Result<BillView, ApplicationError> {
        let bill = self
            .bill_repo
            .find_by_id(bill_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;
        Ok(BillView::from(&bill))
    }

    pub async fn list_bills(
        &self,
        filter: crate::modules::billing::domain::repositories::BillFilter,
    ) -> Result<Vec<BillView>, ApplicationError> {
        let bills = self.bill_repo.list(filter).await?;
        Ok(bills.iter().map(BillView::from).collect())
    }

    pub async fn get_monthly_balances(
        &self,
        household_id: HouseholdId,
        month: time::Date,
    ) -> Result<Vec<UserBalanceDto>, ApplicationError> {
        let balances = self
            .bill_repo
            .get_monthly_balances(household_id, month)
            .await?;
        Ok(balances)
    }

    pub async fn get_spending_by_category(
        &self,
        household_id: HouseholdId,
        period: crate::modules::household::domain::value_objects::Period,
    ) -> Result<Vec<CategorySpendingDto>, ApplicationError> {
        let spending = self
            .bill_repo
            .get_spending_by_category(household_id, period)
            .await?;
        Ok(spending)
    }
}

pub struct BillTypeHandler<BT, P, T>
where
    BT: BillTypeRepository,
    P: EventPublisher,
    T: TransactionalEventPublisher,
{
    bill_type_repo: BT,
    event_publisher: P,
    transactional_event_publisher: T,
}

impl<BT, P, T> BillTypeHandler<BT, P, T>
where
    BT: BillTypeRepository,
    P: EventPublisher,
    T: TransactionalEventPublisher,
{
    pub fn new(bill_type_repo: BT, event_publisher: P, transactional_event_publisher: T) -> Self {
        Self {
            bill_type_repo,
            event_publisher,
            transactional_event_publisher,
        }
    }

    pub async fn create_bill_type(
        &self,
        cmd: crate::modules::billing::application::commands::CreateBillTypeCommand,
    ) -> Result<crate::modules::billing::application::dtos::BillTypeView, ApplicationError> {
        let mut bill_type = crate::modules::billing::domain::aggregates::BillType::create(
            cmd.household_id,
            cmd.name,
            cmd.category,
            cmd.recurrence,
            cmd.default_items,
            cmd.created_by,
        )?;

        self.bill_type_repo.save(&bill_type).await?;
        self.event_publisher
            .publish(bill_type.take_events())
            .await?;

        Ok(crate::modules::billing::application::dtos::BillTypeView::from(&bill_type))
    }

    pub async fn get_bill_type(
        &self,
        bill_type_id: BillTypeId,
    ) -> Result<crate::modules::billing::application::dtos::BillTypeView, ApplicationError> {
        let bill_type = self
            .bill_type_repo
            .find_by_id(bill_type_id)
            .await?
            .ok_or(ApplicationError::BillTypeNotFound)?;
        Ok(crate::modules::billing::application::dtos::BillTypeView::from(&bill_type))
    }

    pub async fn list_bill_types(
        &self,
        household_id: HouseholdId,
    ) -> Result<Vec<crate::modules::billing::application::dtos::BillTypeView>, ApplicationError>
    {
        let bill_types = self.bill_type_repo.list_active(household_id).await?;
        Ok(bill_types
            .iter()
            .map(crate::modules::billing::application::dtos::BillTypeView::from)
            .collect())
    }

    pub async fn update_bill_type(
        &self,
        cmd: crate::modules::billing::application::commands::UpdateBillTypeCommand,
    ) -> Result<(), ApplicationError> {
        let mut bill_type = self
            .bill_type_repo
            .find_by_id(cmd.bill_type_id)
            .await?
            .ok_or(ApplicationError::BillTypeNotFound)?;

        bill_type.update_config(cmd.name, cmd.category, cmd.recurrence);
        self.bill_type_repo.save(&bill_type).await?;
        self.event_publisher
            .publish(bill_type.take_events())
            .await?;

        Ok(())
    }

    // UnitOfWork-based methods for outbox pattern
    pub async fn create_bill_type_with_uow(
        &self,
        cmd: crate::modules::billing::application::commands::CreateBillTypeCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<crate::modules::billing::application::dtos::BillTypeView, ApplicationError> {
        let mut bill_type = crate::modules::billing::domain::aggregates::BillType::create(
            cmd.household_id,
            cmd.name,
            cmd.category,
            cmd.recurrence,
            cmd.default_items,
            cmd.created_by,
        )?;

        crate::modules::billing::domain::repositories::BillTypeRepository::save(
            uow.bill_type_repo().await,
            &bill_type,
        )
        .await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.transactional_event_publisher
                .publish_to_outbox(tx, bill_type.take_events())
                .await?;
        }

        Ok(crate::modules::billing::application::dtos::BillTypeView::from(&bill_type))
    }

    pub async fn update_bill_type_with_uow(
        &self,
        cmd: crate::modules::billing::application::commands::UpdateBillTypeCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError> {
        let mut bill_type =
            crate::modules::billing::domain::repositories::BillTypeRepository::find_by_id(
                uow.bill_type_repo().await,
                cmd.bill_type_id,
            )
            .await?
            .ok_or(ApplicationError::BillTypeNotFound)?;

        bill_type.update_config(cmd.name, cmd.category, cmd.recurrence);
        crate::modules::billing::domain::repositories::BillTypeRepository::save(
            uow.bill_type_repo().await,
            &bill_type,
        )
        .await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.transactional_event_publisher
                .publish_to_outbox(tx, bill_type.take_events())
                .await?;
        }

        Ok(())
    }
}

// Trait implementations for BillCommandHandler
#[async_trait::async_trait]
impl<B, BT, H, M, P, T, O> BillCommandHandlerTrait for BillCommandHandler<B, BT, H, M, P, T, O>
where
    B: BillRepository + Send + Sync,
    BT: BillTypeRepository + Send + Sync,
    H: HouseholdRepository + Send + Sync,
    M: MemberRepository + Send + Sync,
    P: EventPublisher + Send + Sync,
    T: TransactionalEventPublisher + Send + Sync,
    O: OcrService + Send + Sync,
{
    type BillRepo = B;
    type BillTypeRepo = BT;
    type HouseholdRepo = H;
    type MemberRepo = M;
    type EventPub = P;
    type TransactionalEventPub = T;
    type OcrSvc = O;

    fn bill_repo(&self) -> &Self::BillRepo {
        &self.bill_repo
    }
    fn bill_type_repo(&self) -> &Self::BillTypeRepo {
        &self.bill_type_repo
    }
    fn household_repo(&self) -> &Self::HouseholdRepo {
        &self.household_repo
    }
    fn member_repo(&self) -> &Self::MemberRepo {
        &self.member_repo
    }
    fn event_publisher(&self) -> &Self::EventPub {
        &self.event_publisher
    }
    fn transactional_event_publisher(&self) -> &Self::TransactionalEventPub {
        &self.transactional_event_publisher
    }
    fn ocr_service(&self) -> &Self::OcrSvc {
        &self.ocr_service
    }

    async fn create_bill(&self, cmd: CreateBillCommand) -> Result<BillView, ApplicationError> {
        self.create_bill(cmd).await
    }

    async fn create_bill_from_ocr(
        &self,
        cmd: CreateBillFromOCRCommand,
    ) -> Result<BillView, ApplicationError> {
        self.create_bill_from_ocr(cmd).await
    }

    async fn confirm_bill(&self, cmd: ConfirmBillCommand) -> Result<(), ApplicationError> {
        self.confirm_bill(cmd).await
    }

    async fn settle_bill(&self, cmd: SettleBillCommand) -> Result<(), ApplicationError> {
        self.settle_bill(cmd).await
    }

    async fn update_bill_splits(
        &self,
        cmd: UpdateBillSplitsCommand,
    ) -> Result<(), ApplicationError> {
        self.update_bill_splits(cmd).await
    }

    async fn create_bill_with_uow(
        &self,
        cmd: CreateBillCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<BillView, ApplicationError> {
        self.create_bill_with_uow(cmd, uow).await
    }

    async fn create_bill_from_ocr_with_uow(
        &self,
        cmd: CreateBillFromOCRCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<BillView, ApplicationError> {
        self.create_bill_from_ocr_with_uow(cmd, uow).await
    }

    async fn confirm_bill_with_uow(
        &self,
        cmd: ConfirmBillCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError> {
        self.confirm_bill_with_uow(cmd, uow).await
    }

    async fn settle_bill_with_uow(
        &self,
        cmd: SettleBillCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError> {
        self.settle_bill_with_uow(cmd, uow).await
    }

    async fn update_bill_splits_with_uow(
        &self,
        cmd: UpdateBillSplitsCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError> {
        self.update_bill_splits_with_uow(cmd, uow).await
    }
}

// Trait implementations for BillQueryHandler
#[async_trait::async_trait]
impl<B, BT, H, M> BillQueryHandlerTrait for BillQueryHandler<B, BT, H, M>
where
    B: BillRepository + Send + Sync,
    BT: BillTypeRepository + Send + Sync,
    H: HouseholdRepository + Send + Sync,
    M: MemberRepository + Send + Sync,
{
    type BillRepo = B;
    type BillTypeRepo = BT;
    type HouseholdRepo = H;
    type MemberRepo = M;

    fn bill_repo(&self) -> &Self::BillRepo {
        &self.bill_repo
    }
    fn bill_type_repo(&self) -> &Self::BillTypeRepo {
        &self.bill_type_repo
    }
    fn household_repo(&self) -> &Self::HouseholdRepo {
        &self.household_repo
    }
    fn member_repo(&self) -> &Self::MemberRepo {
        &self.member_repo
    }

    async fn get_bill(&self, bill_id: BillId) -> Result<BillView, ApplicationError> {
        self.get_bill(bill_id).await
    }

    async fn list_bills(
        &self,
        filter: crate::modules::billing::domain::repositories::BillFilter,
    ) -> Result<Vec<BillView>, ApplicationError> {
        self.list_bills(filter).await
    }

    async fn get_monthly_balances(
        &self,
        household_id: HouseholdId,
        month: time::Date,
    ) -> Result<Vec<UserBalanceDto>, ApplicationError> {
        self.get_monthly_balances(household_id, month).await
    }

    async fn get_spending_by_category(
        &self,
        household_id: HouseholdId,
        period: crate::modules::household::domain::value_objects::Period,
    ) -> Result<Vec<CategorySpendingDto>, ApplicationError> {
        self.get_spending_by_category(household_id, period).await
    }
}

// Trait implementations for BillTypeHandler
#[async_trait::async_trait]
impl<BT, P, T> BillTypeHandlerTrait for BillTypeHandler<BT, P, T>
where
    BT: BillTypeRepository + Send + Sync,
    P: EventPublisher + Send + Sync,
    T: TransactionalEventPublisher + Send + Sync,
{
    type BillTypeRepo = BT;
    type EventPub = P;
    type TransactionalEventPub = T;

    fn bill_type_repo(&self) -> &Self::BillTypeRepo {
        &self.bill_type_repo
    }
    fn event_publisher(&self) -> &Self::EventPub {
        &self.event_publisher
    }
    fn transactional_event_publisher(&self) -> &Self::TransactionalEventPub {
        &self.transactional_event_publisher
    }

    async fn create_bill_type(
        &self,
        cmd: crate::modules::billing::application::commands::CreateBillTypeCommand,
    ) -> Result<crate::modules::billing::application::dtos::BillTypeView, ApplicationError> {
        self.create_bill_type(cmd).await
    }

    async fn get_bill_type(
        &self,
        bill_type_id: BillTypeId,
    ) -> Result<crate::modules::billing::application::dtos::BillTypeView, ApplicationError> {
        self.get_bill_type(bill_type_id).await
    }

    async fn list_bill_types(
        &self,
        household_id: HouseholdId,
    ) -> Result<Vec<crate::modules::billing::application::dtos::BillTypeView>, ApplicationError>
    {
        self.list_bill_types(household_id).await
    }

    async fn update_bill_type(
        &self,
        cmd: crate::modules::billing::application::commands::UpdateBillTypeCommand,
    ) -> Result<(), ApplicationError> {
        self.update_bill_type(cmd).await
    }

    async fn create_bill_type_with_uow(
        &self,
        cmd: crate::modules::billing::application::commands::CreateBillTypeCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<crate::modules::billing::application::dtos::BillTypeView, ApplicationError> {
        self.create_bill_type_with_uow(cmd, uow).await
    }

    async fn update_bill_type_with_uow(
        &self,
        cmd: crate::modules::billing::application::commands::UpdateBillTypeCommand,
        uow: &mut crate::modules::billing::infrastructure::persistence::BillingUnitOfWork,
    ) -> Result<(), ApplicationError> {
        self.update_bill_type_with_uow(cmd, uow).await
    }
}
