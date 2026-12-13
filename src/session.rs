use crate::{Error, Result};
use std::fmt;

/// `Debug` redacts the value. Dropping it does not zero memory.
#[derive(Clone, Eq, PartialEq)]
pub struct SecretString(String);

impl SecretString {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl From<String> for SecretString {
    fn from(value: String) -> Self {
        Self(value)
    }
}
impl From<&str> for SecretString {
    fn from(value: &str) -> Self {
        Self(value.into())
    }
}

#[derive(Clone, Debug)]
pub struct Guest {
    pub nickname: String,
    pub password: SecretString,
}

impl Guest {
    pub fn new(nickname: impl Into<String>, password: impl Into<SecretString>) -> Result<Self> {
        let value = Self {
            nickname: nickname.into(),
            password: password.into(),
        };
        if value.nickname.trim().is_empty() || value.password.expose().is_empty() {
            return Err(Error::InvalidInput {
                field: "guest",
                reason: "nickname and password are required",
            });
        }
        Ok(value)
    }
}

#[derive(Clone, Debug)]
pub struct MemberSession {
    confirm_id: SecretString,
    pub user_no: String,
    pub nickname: String,
    pub session_type: String,
}

impl MemberSession {
    pub fn new(confirm_id: impl Into<SecretString>) -> Result<Self> {
        let confirm_id = confirm_id.into();
        if confirm_id.expose().trim().is_empty() {
            return Err(Error::InvalidInput {
                field: "confirm id",
                reason: "must not be empty",
            });
        }
        Ok(Self {
            confirm_id,
            user_no: String::new(),
            nickname: String::new(),
            session_type: String::new(),
        })
    }

    pub fn confirm_id(&self) -> &str {
        self.confirm_id.expose()
    }
}

#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub enum Session {
    #[default]
    Anonymous,
    Guest(Guest),
    Member(MemberSession),
}

impl Session {
    pub fn member(&self) -> Option<&MemberSession> {
        match self {
            Self::Member(value) => Some(value),
            _ => None,
        }
    }
}
