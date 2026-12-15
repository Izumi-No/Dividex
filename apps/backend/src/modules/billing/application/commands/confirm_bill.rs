use crate::modules::billing::application::errors::ApplicationError;
use crate::modules::billing::domain::value_objects::BillId;
use crate::modules::household::domain::value_objects::MemberId;

#[derive(Debug, Clone)]
pub struct ConfirmBillCommand {
    pub bill_id: BillId,
    pub confirmed_by: MemberId,
}

impl ConfirmBillCommand {
    pub fn try_from_input(
        bill_id: BillId,
        confirmed_by: MemberId,
    ) -> Result<Self, ApplicationError> {
        Ok(Self {
            bill_id,
            confirmed_by,
        })
    }
}
