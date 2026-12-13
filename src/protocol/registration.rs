use super::{Endpoint, Fields, field, single};
use crate::{
    AppIdentity, AppRegistration, Context, Error, Result,
    http::{Body, Method, Request},
};
use sha2::{Digest, Sha256};
use std::fmt::Write;

pub struct ReadAppCheck;

pub struct AppCheck {
    pub date: String,
}

impl Endpoint for ReadAppCheck {
    type Output = AppCheck;

    fn request(&self, context: &Context) -> Result<Request> {
        Ok(super::base_request(
            Method::Get,
            context.endpoints.main("json0/app_check_A_rina_new.php"),
            Body::Empty,
        ))
    }

    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let value = single(body)?;
        if value.get("result").is_none() {
            return Err(Error::Protocol("app_check did not include a result"));
        }
        let date = value
            .get("date")
            .and_then(|value| value.as_str())
            .filter(|date| !date.trim().is_empty())
            .ok_or(Error::Protocol("app_check did not include a date"))?;
        Ok(AppCheck { date: date.into() })
    }
}

pub struct VerifyApp<'a> {
    pub registration: &'a AppRegistration,
    pub date: String,
}

impl Endpoint for VerifyApp<'_> {
    type Output = AppIdentity;

    fn request(&self, context: &Context) -> Result<Request> {
        if self.date.trim().is_empty() {
            return Err(Error::InvalidInput {
                field: "app check date",
                reason: "must not be empty",
            });
        }
        let mut fields = Fields::new();
        field(&mut fields, "value_token", value_token(&self.date));
        field(&mut fields, "signature", self.registration.signature());
        field(&mut fields, "pkg", self.registration.package());
        field(&mut fields, "vCode", self.registration.version_code());
        field(&mut fields, "vName", self.registration.version_name());
        field(
            &mut fields,
            "client_token",
            self.registration
                .client_token()
                .map(|token| token.expose())
                .unwrap_or(""),
        );
        Ok(super::base_request(
            Method::Post,
            context.endpoints.auth("auth/mobile_app_verification"),
            Body::Form { fields },
        ))
    }

    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let value = single(body)?;
        if value.get("result").is_none() {
            return Err(Error::Protocol("verification did not include a result"));
        }
        let app_id = value
            .get("app_id")
            .and_then(|value| value.as_str())
            .filter(|id| !id.trim().is_empty())
            .ok_or(Error::Protocol("verification did not return an app_id"))?;
        let mut identity = AppIdentity::new(app_id)?;
        if let Some(token) = self.registration.client_token() {
            identity = identity.with_client_token(token.clone());
        }
        Ok(identity)
    }
}

fn value_token(date: &str) -> String {
    let digest = Sha256::digest(format!("dcArdchk_{date}").as_bytes());
    let mut token = String::with_capacity(64);
    for byte in digest {
        write!(token, "{byte:02x}").expect("writing to String cannot fail");
    }
    token
}
