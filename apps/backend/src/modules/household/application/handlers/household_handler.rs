use crate::modules::household::application::commands::{
    AddMemberCommand, CreateHouseholdCommand, RemoveMemberCommand, UpdateHouseholdNameCommand,
    UpdateMemberWeightCommand,
};
use crate::modules::household::application::dtos::output::{
    HouseholdDetailView, HouseholdView, MemberView,
};
use crate::modules::household::application::errors::ApplicationError;
use crate::modules::household::application::ports::{
    EventPublisher, HouseholdRepository, MemberRepository, TransactionalEventPublisher, UnitOfWork,
};
use crate::modules::household::domain::aggregates::Household;
use crate::modules::household::domain::value_objects::HouseholdId;
use crate::modules::identity::domain::value_objects::UserId;

pub struct HouseholdHandler<R, M, P, T>
where
    R: HouseholdRepository,
    M: MemberRepository,
    P: EventPublisher,
    T: TransactionalEventPublisher,
{
    household_repo: R,
    member_repo: M,
    event_publisher: P,
    transactional_event_publisher: T,
}

impl<R, M, P, T> HouseholdHandler<R, M, P, T>
where
    R: HouseholdRepository,
    M: MemberRepository,
    P: EventPublisher,
    T: TransactionalEventPublisher,
{
    pub fn new(
        household_repo: R,
        member_repo: M,
        event_publisher: P,
        transactional_event_publisher: T,
    ) -> Self {
        Self {
            household_repo,
            member_repo,
            event_publisher,
            transactional_event_publisher,
        }
    }

    pub async fn create_household(
        &self,
        cmd: CreateHouseholdCommand,
    ) -> Result<HouseholdView, ApplicationError> {
        let mut household = Household::create(cmd.name, cmd.created_by)?;
        self.household_repo.save(&household).await?;
        self.event_publisher
            .publish(household.take_events())
            .await?;
        Ok(HouseholdView::from(&household))
    }

    pub async fn get_household(
        &self,
        household_id: HouseholdId,
    ) -> Result<HouseholdDetailView, ApplicationError> {
        let household = self
            .household_repo
            .find_by_id(&household_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;
        Ok(HouseholdDetailView::from(&household))
    }

    pub async fn get_household_by_user(
        &self,
        user_id: UserId,
    ) -> Result<HouseholdDetailView, ApplicationError> {
        let household = self
            .household_repo
            .find_by_user_id(&user_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;
        Ok(HouseholdDetailView::from(&household))
    }

    pub async fn list_households(
        &self,
        limit: u32,
        cursor: Option<uuid::Uuid>,
    ) -> Result<Vec<HouseholdView>, ApplicationError> {
        let households = self.household_repo.find_all().await?;

        let mut views: Vec<HouseholdView> = households.iter().map(HouseholdView::from).collect();
        // Stable, deterministic ordering (newest first) for cursor pagination.
        views.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));

        if let Some(cursor) = cursor {
            if let Some(pos) = views.iter().position(|v| v.id == cursor) {
                views = views.into_iter().skip(pos + 1).collect();
            } else {
                views.clear();
            }
        }

        let limit = limit.clamp(1, 100) as usize;
        views.truncate(limit);
        Ok(views)
    }

    pub async fn update_household_name(
        &self,
        cmd: UpdateHouseholdNameCommand,
    ) -> Result<(), ApplicationError> {
        let mut household = self
            .household_repo
            .find_by_id(&cmd.household_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;
        household.update_name(cmd.name)?;
        self.household_repo.save(&household).await?;
        self.event_publisher
            .publish(household.take_events())
            .await?;
        Ok(())
    }

    pub async fn add_member(&self, cmd: AddMemberCommand) -> Result<MemberView, ApplicationError> {
        let mut household = self
            .household_repo
            .find_by_id(&cmd.household_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;

        let member_id = household.add_member(
            cmd.user_id,
            cmd.name,
            cmd.weight,
            cmd.is_admin,
            cmd.added_by,
        )?;

        self.household_repo.save(&household).await?;
        self.event_publisher
            .publish(household.take_events())
            .await?;

        let member = self
            .member_repo
            .find_by_id(&member_id)
            .await?
            .ok_or(ApplicationError::MemberNotFound)?;

        Ok(MemberView::from(&member))
    }

    pub async fn remove_member(&self, cmd: RemoveMemberCommand) -> Result<(), ApplicationError> {
        let mut household = self
            .household_repo
            .find_by_id(&cmd.household_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;

        household.remove_member(cmd.member_id, cmd.removed_by)?;
        self.household_repo.save(&household).await?;
        self.event_publisher
            .publish(household.take_events())
            .await?;

        Ok(())
    }

    pub async fn update_member_weight(
        &self,
        cmd: UpdateMemberWeightCommand,
    ) -> Result<(), ApplicationError> {
        let mut household = self
            .household_repo
            .find_by_id(&cmd.household_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;

        household.update_member_weight(cmd.member_id, cmd.weight, cmd.updated_by)?;
        self.household_repo.save(&household).await?;
        self.event_publisher
            .publish(household.take_events())
            .await?;

        Ok(())
    }
}

/// UnitOfWork-based methods for atomic operations with outbox pattern
impl<R, M, P, T> HouseholdHandler<R, M, P, T>
where
    R: HouseholdRepository,
    M: MemberRepository,
    P: EventPublisher,
    T: TransactionalEventPublisher,
{
    pub async fn create_household_with_uow(
        &self,
        cmd: CreateHouseholdCommand,
        uow: &mut impl UnitOfWork,
    ) -> Result<HouseholdView, ApplicationError> {
        let mut household = Household::create(cmd.name, cmd.created_by)?;
        uow.household_repo().await.save(&household).await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.transactional_event_publisher
                .publish_to_outbox(tx, household.take_events())
                .await?;
        }

        Ok(HouseholdView::from(&household))
    }

    pub async fn add_member_with_uow(
        &self,
        cmd: AddMemberCommand,
        uow: &mut impl UnitOfWork,
    ) -> Result<MemberView, ApplicationError> {
        let mut household = uow
            .household_repo()
            .await
            .find_by_id(&cmd.household_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;

        let member_id = household.add_member(
            cmd.user_id,
            cmd.name,
            cmd.weight,
            cmd.is_admin,
            cmd.added_by,
        )?;

        uow.household_repo().await.save(&household).await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.transactional_event_publisher
                .publish_to_outbox(tx, household.take_events())
                .await?;
        }

        let member = uow
            .member_repo()
            .await
            .find_by_id(&member_id)
            .await?
            .ok_or(ApplicationError::MemberNotFound)?;

        Ok(MemberView::from(&member))
    }

    pub async fn remove_member_with_uow(
        &self,
        cmd: RemoveMemberCommand,
        uow: &mut impl UnitOfWork,
    ) -> Result<(), ApplicationError> {
        let mut household = uow
            .household_repo()
            .await
            .find_by_id(&cmd.household_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;

        household.remove_member(cmd.member_id, cmd.removed_by)?;
        uow.household_repo().await.save(&household).await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.transactional_event_publisher
                .publish_to_outbox(tx, household.take_events())
                .await?;
        }

        Ok(())
    }

    pub async fn update_member_weight_with_uow(
        &self,
        cmd: UpdateMemberWeightCommand,
        uow: &mut impl UnitOfWork,
    ) -> Result<(), ApplicationError> {
        let mut household = uow
            .household_repo()
            .await
            .find_by_id(&cmd.household_id)
            .await?
            .ok_or(ApplicationError::NotFound)?;

        household.update_member_weight(cmd.member_id, cmd.weight, cmd.updated_by)?;
        uow.household_repo().await.save(&household).await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.transactional_event_publisher
                .publish_to_outbox(tx, household.take_events())
                .await?;
        }

        Ok(())
    }
}
