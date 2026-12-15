use crate::modules::household::domain::value_objects::MemberId;
use crate::modules::billing::application::errors::ApplicationError;
use crate::modules::billing::domain::value_objects::BillId;

#[derive(Debug, Clone)]
pub struct SettleBillCommand {
    pub bill_id: BillId,
    pub settled_by: MemberId,
}

impl SettleBillCommand {
    pub fn try_from_input(
        bill_id: BillId,
        settled_by: MemberId,
    ) -> Result<Self, ApplicationError> {
        Ok(Self {
            bill_id,
            settled_by,
        })
    }
}