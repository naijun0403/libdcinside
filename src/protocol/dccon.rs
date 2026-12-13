use super::{Endpoint, Fields, field, json_output, optional};
use crate::{
    Context, Result,
    http::Request,
    model::{DcconDetail, DcconInsertion, DcconList, MutationResult},
};

fn request(cx: &Context, mode: &str, mut fields: Fields) -> Result<Request> {
    field(&mut fields, "type", mode);
    optional(&mut fields, "user_id", cx.confirm_id());
    super::form(cx, "api/dccon.php", fields)
}

fn validate(value: u64) -> Result<()> {
    if value == 0 {
        return Err(crate::Error::InvalidInput {
            field: "dccon id",
            reason: "must be greater than zero",
        });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub struct ListDccon;

impl Endpoint for ListDccon {
    json_output!(DcconList);
    fn request(&self, cx: &Context) -> Result<Request> {
        request(cx, "list", Vec::new())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReadDccon {
    pub package: u64,
}

impl Endpoint for ReadDccon {
    json_output!(DcconDetail);
    fn request(&self, cx: &Context) -> Result<Request> {
        validate(self.package)?;
        let mut fields = Vec::new();
        field(&mut fields, "package_idx", self.package);
        request(cx, "package_detail", fields)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BuyDccon {
    pub package: u64,
}

impl Endpoint for BuyDccon {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        validate(self.package)?;
        if cx.confirm_id().is_none() {
            return Err(crate::Error::AuthenticationRequired);
        }
        let mut fields = Vec::new();
        field(&mut fields, "package_idx", self.package);
        request(cx, "buy_dccon", fields)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct InsertDccon {
    pub package: u64,
    pub detail: u64,
}

impl Endpoint for InsertDccon {
    json_output!(DcconInsertion);
    fn request(&self, cx: &Context) -> Result<Request> {
        validate(self.package)?;
        validate(self.detail)?;
        let mut fields = Vec::new();
        field(&mut fields, "package_idx", self.package);
        field(&mut fields, "detail_idx", self.detail);
        request(cx, "insert", fields)
    }
}
