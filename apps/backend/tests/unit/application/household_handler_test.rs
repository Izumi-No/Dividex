//! Unit tests for the household application handler using mocked ports.

use backend::modules::household::application::commands::{
    AddMemberCommand, CreateHouseholdCommand, RemoveMemberCommand, UpdateHouseholdNameCommand,
};
use backend::modules::household::application::errors::ApplicationError;
use backend::modules::household::application::handlers::HouseholdHandler;
use backend::modules::household::application::ports::{
    EventPublishError, EventPublisher, HouseholdRepository, MemberRepository,
};
use backend::modules::household::domain::aggregates::Household;
use backend::modules::household::domain::entities::Member;
use backend::modules::household::domain::events::DomainEvent;
use backend::modules::household::domain::repositories::HouseholdRepositoryError;
use backend::modules::household::domain::value_objects::{HouseholdId, MemberId, Weight};
use backend::modules::identity::domain::value_objects::UserId;
use mockall::mock;
use time::OffsetDateTime;
use uuid::Uuid;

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
    impl backend::modules::household::application::ports::EventPublisher for TransactionalEventPub {
        async fn publish(&self, events: Vec<DomainEvent>) -> Result<(), backend::modules::household::application::ports::EventPublishError>;
    }
    #[async_trait::async_trait]
    impl backend::modules::household::application::ports::TransactionalEventPublisher for TransactionalEventPub {
        async fn publish_to_outbox(
            &self,
            tx: &mut sqlx::Transaction<'static, sqlx::Postgres>,
            events: Vec<DomainEvent>,
        ) -> Result<(), backend::modules::household::application::ports::EventPublishError>;
    }
}

fn owner_id() -> UserId {
    UserId::from(Uuid::from_u128(1))
}

#[tokio::test]
async fn create_household_persists_and_publishes_created_event() {
    let mut household_repo = MockHouseholdRepo::new();
    let member_repo = MockMemberRepo::new();
    let mut publisher = MockEventPub::new();

    household_repo
        .expect_save()
        .times(1)
        .withf(|household| household.name() == "Home" && household.active_members().len() == 1)
        .returning(|_| Ok(()));

    publisher
        .expect_publish()
        .times(1)
        .withf(|events| matches!(events.as_slice(), [DomainEvent::HouseholdCreated { .. }]))
        .returning(|_| Ok(()));

    let handler = HouseholdHandler::new(
        household_repo,
        member_repo,
        publisher,
        MockTransactionalEventPub::new(),
    );
    let cmd = CreateHouseholdCommand::try_from_input("  Home  ".to_string(), owner_id())
        .expect("valid command");

    let view = handler
        .create_household(cmd)
        .await
        .expect("household created");

    assert_eq!(view.name, "Home");
    assert_eq!(view.created_by, Uuid::from_u128(1));
    assert_eq!(view.member_count, 1);
}

#[tokio::test]
async fn get_household_returns_not_found_when_repository_is_empty() {
    let mut household_repo = MockHouseholdRepo::new();
    household_repo
        .expect_find_by_id()
        .times(1)
        .returning(|_| Ok(None));

    let handler = HouseholdHandler::new(
        household_repo,
        MockMemberRepo::new(),
        MockEventPub::new(),
        MockTransactionalEventPub::new(),
    );

    let error = handler
        .get_household(HouseholdId::default())
        .await
        .expect_err("missing household must error");

    assert!(matches!(error, ApplicationError::NotFound));
}

#[tokio::test]
async fn add_member_updates_aggregate_and_returns_member_view() {
    let mut household = Household::create("Home".to_string(), owner_id()).expect("household");
    // Drop the creation event so only the add-member event is published.
    household.take_events();

    let household_id = household.id();
    let member_household_id: Uuid = household_id.into();
    let partner_id = UserId::from(Uuid::from_u128(2));
    let now = OffsetDateTime::now_utc();

    let mut household_repo = MockHouseholdRepo::new();
    household_repo
        .expect_find_by_id()
        .times(1)
        .returning(move |_| Ok(Some(household.clone())));
    household_repo
        .expect_save()
        .times(1)
        .withf(|household| household.active_members().len() == 2)
        .returning(|_| Ok(()));

    let mut member_repo = MockMemberRepo::new();
    member_repo
        .expect_find_by_id()
        .times(1)
        .returning(move |id| {
            Ok(Some(Member::reconstruct(
                *id,
                member_household_id,
                partner_id,
                "Partner".to_string(),
                Weight::from_basis_points(5_000).expect("weight"),
                false,
                now,
                None,
            )))
        });

    let mut publisher = MockEventPub::new();
    publisher
        .expect_publish()
        .times(1)
        .withf(|events| matches!(events.as_slice(), [DomainEvent::MemberAdded { .. }]))
        .returning(|_| Ok(()));

    let handler = HouseholdHandler::new(
        household_repo,
        member_repo,
        publisher,
        MockTransactionalEventPub::new(),
    );
    let cmd = AddMemberCommand::try_from_input(
        household_id,
        partner_id,
        "Partner".to_string(),
        5_000,
        false,
        owner_id(),
    )
    .expect("valid command");

    let view = handler.add_member(cmd).await.expect("member added");

    assert_eq!(view.name, "Partner");
    assert_eq!(view.user_id, Uuid::from_u128(2));
    assert_eq!(view.weight_bps, 5_000);
    assert!(!view.is_admin);
}

#[tokio::test]
async fn update_household_name_persists_trimmed_name() {
    let mut household = Household::create("Home".to_string(), owner_id()).expect("household");
    household.take_events();
    let household_id = household.id();

    let mut household_repo = MockHouseholdRepo::new();
    household_repo
        .expect_find_by_id()
        .times(1)
        .returning(move |_| Ok(Some(household.clone())));
    household_repo
        .expect_save()
        .times(1)
        .withf(|household| household.name() == "New Home")
        .returning(|_| Ok(()));

    let mut publisher = MockEventPub::new();
    publisher
        .expect_publish()
        .times(1)
        .withf(|events| events.is_empty())
        .returning(|_| Ok(()));

    let handler = HouseholdHandler::new(
        household_repo,
        MockMemberRepo::new(),
        publisher,
        MockTransactionalEventPub::new(),
    );
    let cmd = UpdateHouseholdNameCommand::try_from_input(household_id, " New Home ".to_string())
        .expect("valid command");

    handler.update_household_name(cmd).await.expect("renamed");
}

#[tokio::test]
async fn removing_the_last_admin_is_rejected_before_saving() {
    let mut household = Household::create("Home".to_string(), owner_id()).expect("household");
    household.take_events();
    let household_id = household.id();
    let owner_member_id = household
        .active_members()
        .first()
        .expect("creator member")
        .id();

    let mut household_repo = MockHouseholdRepo::new();
    household_repo
        .expect_find_by_id()
        .times(1)
        .returning(move |_| Ok(Some(household.clone())));
    household_repo.expect_save().times(0);

    let handler = HouseholdHandler::new(
        household_repo,
        MockMemberRepo::new(),
        MockEventPub::new(),
        MockTransactionalEventPub::new(),
    );
    let cmd = RemoveMemberCommand::try_from_input(household_id, owner_member_id, owner_id())
        .expect("valid command");

    let error = handler
        .remove_member(cmd)
        .await
        .expect_err("last admin cannot be removed");

    assert!(matches!(error, ApplicationError::LastAdmin));
}
