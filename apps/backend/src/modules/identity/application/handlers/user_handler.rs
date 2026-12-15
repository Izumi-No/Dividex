use crate::modules::identity::application::commands::{
    ChangePassword, DemoteUser, RegisterUser, RemoveUser,
};
use crate::modules::identity::application::dtos::input::{
    ChangePasswordInput, DemoteInput, RegisterInput, RemoveInput,
};
use crate::modules::identity::application::dtos::output::UserView;
use crate::modules::identity::application::errors::ApplicationError;
use crate::modules::identity::application::ports::event_publisher::TransactionalEventPublisher;
use crate::modules::identity::application::ports::{
    EventPublisher, PasswordHasher, UserRepository,
};
use crate::modules::identity::domain::{User, UserId};
use crate::modules::identity::infrastructure::persistence::TypedUnitOfWork;

pub struct UserHandler<R, P, H>
where
    R: UserRepository,
    P: EventPublisher,
    H: PasswordHasher,
{
    repo: R,
    publisher: P,
    hasher: H,
}

impl<R, P, H> UserHandler<R, P, H>
where
    R: UserRepository,
    P: EventPublisher,
    H: PasswordHasher,
{
    pub fn new(repo: R, publisher: P, hasher: H) -> Self {
        Self {
            repo,
            publisher,
            hasher,
        }
    }

    pub async fn count_active_admins(&self) -> Result<usize, ApplicationError> {
        self.repo
            .count_active_admins()
            .await
            .map_err(ApplicationError::Repository)
    }

    pub async fn register(&self, input: RegisterInput) -> Result<UserView, ApplicationError> {
        let cmd = RegisterUser::try_from_input(input, &self.hasher).await?;

        if self.repo.find_by_email(&cmd.email).await?.is_some() {
            return Err(ApplicationError::UserAlreadyExists);
        }

        let mut user = User::register(cmd.email, cmd.role, cmd.password_hash);
        self.repo.save(&user).await?;
        self.publisher.publish(user.take_events()).await?;

        Ok(UserView::from(&user))
    }

    pub async fn change_password(
        &self,
        user_id: UserId,
        input: ChangePasswordInput,
    ) -> Result<(), ApplicationError> {
        let cmd = ChangePassword::try_from_input(user_id, input)?;
        let mut user = self
            .repo
            .find_by_id(&cmd.user_id)
            .await?
            .ok_or(ApplicationError::UserNotFound)?;

        if !self
            .hasher
            .verify(&cmd.current_password, user.password_hash())
            .await?
        {
            return Err(ApplicationError::InvalidCredentials);
        }

        let new_hash = self.hasher.hash(&cmd.new_password).await?;
        user.change_password(new_hash);
        self.repo.save(&user).await?;
        self.publisher.publish(user.take_events()).await?;

        Ok(())
    }

    pub async fn get_user(&self, user_id: UserId) -> Result<UserView, ApplicationError> {
        let user = self
            .repo
            .find_by_id(&user_id)
            .await?
            .ok_or(ApplicationError::UserNotFound)?;
        Ok(UserView::from(&user))
    }

    pub async fn demote_user(
        &self,
        input: DemoteInput,
        active_admins: usize,
    ) -> Result<(), ApplicationError> {
        let cmd = DemoteUser::try_from_input(input, active_admins)?;
        let mut user = self
            .repo
            .find_by_id(&cmd.user_id)
            .await?
            .ok_or(ApplicationError::UserNotFound)?;

        user.demote_to_member(cmd.active_admins)?;
        self.repo.save(&user).await?;
        self.publisher.publish(user.take_events()).await?;

        Ok(())
    }

    pub async fn remove_user(
        &self,
        input: RemoveInput,
        active_admins: usize,
    ) -> Result<(), ApplicationError> {
        let cmd = RemoveUser::try_from_input(input, active_admins)?;
        let mut user = self
            .repo
            .find_by_id(&cmd.user_id)
            .await?
            .ok_or(ApplicationError::UserNotFound)?;

        user.ensure_removable(cmd.active_admins)?;
        user.mark_removed();
        self.repo.save(&user).await?;
        self.publisher.publish(user.take_events()).await?;

        Ok(())
    }
}

/// UnitOfWork-based methods for atomic operations
impl<R, P, H> UserHandler<R, P, H>
where
    R: UserRepository,
    P: TransactionalEventPublisher,
    H: PasswordHasher,
{
    /// Register using UnitOfWork for atomic save + event publishing
    pub async fn register_with_uow(
        &self,
        input: RegisterInput,
        uow: &mut TypedUnitOfWork,
    ) -> Result<UserView, ApplicationError> {
        let cmd = RegisterUser::try_from_input(input, &self.hasher).await?;

        if uow.find_user_by_email(&cmd.email).await?.is_some() {
            return Err(ApplicationError::UserAlreadyExists);
        }

        let mut user = User::register(cmd.email, cmd.role, cmd.password_hash);
        uow.save_user(&user).await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.publisher
                .publish_to_outbox(tx, user.take_events())
                .await?;
        }

        Ok(UserView::from(&user))
    }

    /// Change password using UnitOfWork for atomic save + event publishing
    pub async fn change_password_with_uow(
        &self,
        user_id: UserId,
        input: ChangePasswordInput,
        uow: &mut TypedUnitOfWork,
    ) -> Result<(), ApplicationError> {
        let cmd = ChangePassword::try_from_input(user_id, input)?;
        let mut user = uow
            .find_user_by_id(&cmd.user_id)
            .await?
            .ok_or(ApplicationError::UserNotFound)?;

        if !self
            .hasher
            .verify(&cmd.current_password, user.password_hash())
            .await?
        {
            return Err(ApplicationError::InvalidCredentials);
        }

        let new_hash = self.hasher.hash(&cmd.new_password).await?;
        user.change_password(new_hash);
        uow.save_user(&user).await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.publisher
                .publish_to_outbox(tx, user.take_events())
                .await?;
        }

        Ok(())
    }

    /// Demote user using UnitOfWork for atomic save + event publishing
    pub async fn demote_user_with_uow(
        &self,
        input: DemoteInput,
        active_admins: usize,
        uow: &mut TypedUnitOfWork,
    ) -> Result<(), ApplicationError> {
        let cmd = DemoteUser::try_from_input(input, active_admins)?;
        let mut user = uow
            .find_user_by_id(&cmd.user_id)
            .await?
            .ok_or(ApplicationError::UserNotFound)?;

        user.demote_to_member(cmd.active_admins)?;
        uow.save_user(&user).await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.publisher
                .publish_to_outbox(tx, user.take_events())
                .await?;
        }

        Ok(())
    }

    /// Remove user using UnitOfWork for atomic save + event publishing
    pub async fn remove_user_with_uow(
        &self,
        input: RemoveInput,
        active_admins: usize,
        uow: &mut TypedUnitOfWork,
    ) -> Result<(), ApplicationError> {
        let cmd = RemoveUser::try_from_input(input, active_admins)?;
        let mut user = uow
            .find_user_by_id(&cmd.user_id)
            .await?
            .ok_or(ApplicationError::UserNotFound)?;

        user.ensure_removable(cmd.active_admins)?;
        user.mark_removed();
        uow.save_user(&user).await?;

        // Publish events to outbox within the same transaction
        if let Some(tx) = uow.transaction() {
            self.publisher
                .publish_to_outbox(tx, user.take_events())
                .await?;
        }

        Ok(())
    }
}
