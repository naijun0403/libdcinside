use super::{Gallery, wire};
use crate::{MemberSession, Result, SecretString};
use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[cfg_attr(
    not(feature = "raw"),
    expect(
        dead_code,
        reason = "extra response fields are only read by raw API consumers"
    )
)]
pub struct LoginResult {
    #[serde(deserialize_with = "wire::boolean")]
    pub result: bool,
    user_id: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub user_no: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub name: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub stype: String,
    #[serde(default, deserialize_with = "wire::number")]
    pub is_adult: u64,
    #[serde(default, deserialize_with = "wire::number")]
    pub is_otp: u64,
    #[serde(default, deserialize_with = "wire::number")]
    pub is_dormancy: u64,
}

impl std::fmt::Debug for LoginResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginResult")
            .field("result", &self.result)
            .field("stype", &self.stype)
            .finish_non_exhaustive()
    }
}

impl LoginResult {
    pub fn into_session(self) -> Result<MemberSession> {
        if !self.result {
            return Err(crate::Error::AuthenticationRequired);
        }
        let mut session = MemberSession::new(SecretString::new(self.user_id))?;
        session.user_no = self.user_no;
        session.nickname = self.name;
        session.session_type = self.stype;
        Ok(session)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct MyGalleries {
    #[serde(rename = "mygall", deserialize_with = "wire::list")]
    pub recent: Vec<Gallery>,
    #[serde(rename = "favori", deserialize_with = "wire::list")]
    pub favorites: Vec<Gallery>,
}
