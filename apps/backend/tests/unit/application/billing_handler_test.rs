//! Unit tests for the billing application handlers using mocked ports.

use backend::modules::billing::application::commands::CreateBillCommand;
use backend::modules::billing::application::errors::ApplicationError;
use backend::modules::billing::application::handlers::BillCommandHandler;
use backend::modules::billing::application::ports::{
    EventPublishError, EventPublisher, HouseholdRepository, MemberRepository, OcrService,
};
use backend::modules::billing::domain::aggregates::{Bill, BillType};
use backend::modules::billing::domain::events::DomainEvent;
use backend::modules::billing::domain::repositories::{
    BillFilter, BillRepository, BillRepositoryError, BillTypeRepository, BillWithRelations,
    CategorySpendingDto, UserBalanceDto,
};
use backend::modules::billing::domain::services::OcrError;
use backend::modules::billing::domain::value_objects::{
    BillCategory, BillId, BillTypeId, OcrResult,
};
use backend::modules::household::domain::aggregates::Household;
use backend::modules::household::domain::entities::Member;
use backend::modules::household::domain::repositories::HouseholdRepositoryError;
use backend::modules::household::domain::value_objects::{
    HouseholdId, MemberId, Money, Period, Weight,
};
use backend::modules::identity::domain::value_objects::UserId;
use mockall::mock;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

mock! {
    pub BillRepo {}
    #[async_trait::async_trait]
    impl BillRepository for BillRepo {
        async fn save(&self, bill: &Bill) -> Result<(), BillRepositoryError>;
        async fn find_by_id(&self, id: BillId) -> Result<Option<Bill>, BillRepositoryError>;
        async fn find_by_id_with_relations(&self, id: BillId) -> Result<Option<BillWithRelations>, BillRepositoryError>;
        async fn list(&self, filter: BillFilter) -> Result<Vec<Bill>, BillRepositoryError>;
        async fn get_monthly_balances(&self, household_id: HouseholdId, month: Date) -> Result<Vec<UserBalanceDto>, BillRepositoryError>;
        async fn get_spending_by_category(&self, household_id: HouseholdId, period: Period) -> Result<Vec<CategorySpendingDto>, BillRepositoryError>;
        async fn find_by_bill_type(&self, bill_type_id: BillTypeId) -> Result<Vec<Bill>, BillRepositoryError>;
    }
}

mock! {
    pub BillTypeRepo {}
    #[async_trait::async_trait]
    impl BillTypeRepository for BillTypeRepo {
        async fn save(&self, bill_type: &BillType) -> Result<(), BillRepositoryError>;
        async fn find_by_id(&self, id: BillTypeId) -> Result<Option<BillType>, BillRepositoryError>;
        async fn list_active(&self, household_id: HouseholdId) -> Result<Vec<BillType>, BillRepositoryError>;
        async fn find_by_category(&self, household_id: HouseholdId, category: BillCategory) -> Result<Vec<BillType>, BillRepositoryError>;
    }
}

mock! {
    pub HouseholdRepo {}
    #[async_trait::async_trait]
    impl HouseholdRepository for HouseholdRepo {
        async fn save(&self, household: &Household) -> Result<(), HouseholdRepositoryError>;
        async fn find_by_id(&self, id: &HouseholdId) -> Result<Option<Household>, HouseholdRepositoryError>;
        async fn find_by_user_id(&self, user_id: &UserId) -> Result<Option<Household>, HouseholdRepositoryError>;
        async fn find_all(&self) -> Result<Vec<Household>, HouseholdRepositoryError>;
    }
}

mock! {
    pub MemberRepo {}
    #[async_trait::async_trait]
    impl MemberRepository for MemberRepo {
        async fn save(&self, member: &Member) -> Result<(), HouseholdRepositoryError>;
        async fn find_by_id(&self, id: &MemberId) -> Result<Option<Member>, HouseholdRepositoryError>;
        async fn find_by_household(&self, household_id: &HouseholdId) -> Result<Vec<Member>, HouseholdRepositoryError>;
        async fn find_by_user_id(&self, user_id: &UserId) -> Result<Option<Member>, HouseholdRepositoryError>;
    }
}

mock! {
    pub EventPub {}
    #[async_trait::async_trait]
    impl EventPublisher for EventPub {
        async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), EventPublishError>;
    }
}

mock! {
    pub TransactionalEventPub {}
    #[async_trait::async_trait]
    impl backend::modules::billing::application::ports::EventPublisher for TransactionalEventPub {
        async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), backend::modules::billing::application::ports::EventPublishError>;
    }
    #[async_trait::async_trait]
    impl backend::modules::billing::application::ports::TransactionalEventPublisher for TransactionalEventPub {
        async fn publish_to_outbox(
            &self,
            tx: &mut sqlx::Transaction<'static, sqlx::Postgres>,
            events: Vec<DomainEvent>,
        ) -> Result<(), backend::modules::billing::application::ports::EventPublishError>;
    }
}

mock! {
    pub OcrSvc {}
    #[async_trait::async_trait]
    impl OcrService for OcrSvc {
        async fn process_image(&self, image_bytes: &[u8]) -> Result<OcrResult, OcrError>;
        async fn process_pdf(&self, pdf_bytes: &[u8]) -> Result<OcrResult, OcrError>;
        fn supported_formats(&self) -> Vec<String>;
    }
}

fn owner_id() -> UserId {
    UserId::from(Uuid::from_u128(10))
}

fn household_with_two_members() -> Household {
    let mut household = Household::create("Home".to_string(), owner_id()).expect("household");
    household
        .add_member(
            UserId::from(Uuid::from_u128(11)),
            "Partner".to_string(),
            Weight::from_basis_points(3_000).expect("weight"),
            false,
            owner_id(),
        )
        .expect("member");
    household.take_events();
    household
}

fn create_bill_command(household: &Household) -> CreateBillCommand {
    CreateBillCommand {
        household_id: household.id(),
        bill_type_id: None,
        name: "Property tax".to_string(),
        category: BillCategory::TaxOther, // Equal split
        period: Period::from_year_month(2026, 1).expect("period"),
        total_amount: Money::from_cents(10_000),
        notes: None,
        items: Vec::new(),
        splits: None,
        created_by: household.active_members()[0].id(),
    }
}

#[tokio::test]
async fn create_bill_calculates_equal_splits_for_active_members() {
    let household = household_with_two_members();
    let contained = household.clone();

    let mut bill_repo = MockBillRepo::new();
    bill_repo
        .expect_save()
        .times(1)
        .withf(|bill| {
            bill.splits().len() == 2
                && bill
                    .splits()
                    .iter()
                    .all(|split| split.amount_calculated() == Money::from_cents(5_000))
        })
        .returning(|_| Ok(()));

    let mut household_repo = MockHouseholdRepo::new();
    household_repo
        .expect_find_by_id()
        .times(1)
        .returning(move |_| Ok(Some(contained.clone())));

    let mut publisher = MockEventPub::new();
    publisher
        .expect_publish()
        .times(1)
        .withf(|events| matches!(events.as_slice(), [DomainEvent::BillCreated { .. }]))
        .returning(|_| Ok(()));

    // create_bill uses the non-transactional event publisher, not transactional
    let transactional_publisher = MockTransactionalEventPub::new();

    let handler = BillCommandHandler::new(
        bill_repo,
        MockBillTypeRepo::new(),
        household_repo,
        MockMemberRepo::new(),
        publisher,
        transactional_publisher,
        MockOcrSvc::new(),
    );

    let view = handler
        .create_bill(create_bill_command(&household))
        .await
        .expect("bill created");

    assert_eq!(view.splits.len(), 2);
    assert_eq!(
        view.splits
            .iter()
            .map(|split| split.amount_calculated.cents)
            .sum::<i64>(),
        10_000
    );
}

#[tokio::test]
async fn create_bill_fails_when_household_does_not_exist() {
    let household = household_with_two_members();

    let mut household_repo = MockHouseholdRepo::new();
    household_repo
        .expect_find_by_id()
        .times(1)
        .returning(|_| Ok(None));

    let handler = BillCommandHandler::new(
        MockBillRepo::new(),
        MockBillTypeRepo::new(),
        household_repo,
        MockMemberRepo::new(),
        MockEventPub::new(),
        MockTransactionalEventPub::new(),
        MockOcrSvc::new(),
    );

    let error = handler
        .create_bill(create_bill_command(&household))
        .await
        .expect_err("missing household must error");

    assert!(matches!(error, ApplicationError::HouseholdNotFound));
}

#[tokio::test]
async fn member_id_for_user_returns_the_bound_member() {
    let household = household_with_two_members();
    let expected_member_id = household.active_members()[1].id();
    let user_id = UserId::from(Uuid::from_u128(11));
    let member = Member::reconstruct(
        expected_member_id,
        household.id().into(),
        user_id,
        "Partner".to_string(),
        Weight::from_basis_points(3_000).expect("weight"),
        false,
        OffsetDateTime::now_utc(),
        None,
    );

    let mut member_repo = MockMemberRepo::new();
    member_repo
        .expect_find_by_user_id()
        .times(1)
        .withf(move |id| *id == user_id)
        .returning(move |_| Ok(Some(member.clone())));

    let handler = BillCommandHandler::new(
        MockBillRepo::new(),
        MockBillTypeRepo::new(),
        MockHouseholdRepo::new(),
        member_repo,
        MockEventPub::new(),
        MockTransactionalEventPub::new(),
        MockOcrSvc::new(),
    );

    let member_id = handler
        .member_id_for_user(user_id)
        .await
        .expect("member resolved");

    assert_eq!(member_id, expected_member_id);
}

#[tokio::test]
async fn member_id_for_user_reports_missing_membership() {
    let mut member_repo = MockMemberRepo::new();
    member_repo
        .expect_find_by_user_id()
        .times(1)
        .returning(|_| Ok(None));

    let handler = BillCommandHandler::new(
        MockBillRepo::new(),
        MockBillTypeRepo::new(),
        MockHouseholdRepo::new(),
        member_repo,
        MockEventPub::new(),
        MockTransactionalEventPub::new(),
        MockOcrSvc::new(),
    );

    let error = handler
        .member_id_for_user(owner_id())
        .await
        .expect_err("missing member must error");

    assert!(matches!(error, ApplicationError::MemberNotFound));
}
