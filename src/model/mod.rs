mod action;
mod comment;
mod dccon;
mod draft;
mod edit;
mod gallery;
mod home;
mod media;
mod membership;
mod poll_frame;
mod post;
mod search;
mod special;
mod user;
pub(crate) mod wire;

pub use action::*;
pub use comment::*;
pub use dccon::*;
pub use draft::*;
pub use gallery::*;
pub use home::*;
pub use media::*;
pub use membership::*;
pub use poll_frame::*;
pub use post::*;
pub use search::*;
pub use special::*;
pub use user::*;

pub(crate) fn valid_local_minute(year: u16, month: u8, day: u8, hour: u8, minute: u8) -> bool {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    (1..=9999).contains(&year) && day != 0 && day <= days && hour <= 23 && minute <= 59
}

#[derive(Clone, Debug, serde::Deserialize)]
#[cfg_attr(
    not(feature = "raw"),
    expect(
        dead_code,
        reason = "extra response fields are only read by raw API consumers"
    )
)]
pub struct ActionResult {
    #[serde(deserialize_with = "wire::boolean")]
    pub result: bool,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub cause: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub message: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub data: Option<u64>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub id: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub word: Option<String>,
}

impl ActionResult {
    pub fn post_id(&self) -> Option<crate::PostId> {
        self.cause
            .as_ref()?
            .parse()
            .ok()
            .and_then(|value| crate::PostId::new(value).ok())
    }
}
