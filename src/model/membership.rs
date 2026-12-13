use super::wire;
use crate::GalleryId;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct ManagedGalleries {
    #[serde(rename = "mymanageList", deserialize_with = "wire::list")]
    pub galleries: Vec<ManagedGallery>,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct ManagedGallery {
    #[serde(rename = "gall_id")]
    pub id: GalleryId,
    #[serde(rename = "gall_koname")]
    pub title: String,
    #[serde(default, rename = "gall_hide", deserialize_with = "wire::number")]
    pub visibility: u64,
    #[serde(default, deserialize_with = "wire::text")]
    pub gall_type: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub manager_type: String,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct JoinedMiniGalleries {
    #[serde(default, rename = "myjoinmini_in", deserialize_with = "wire::list")]
    pub joined: Vec<MiniMembership>,
    #[serde(default, rename = "myjoinmini_hold", deserialize_with = "wire::list")]
    pub pending: Vec<MiniMembership>,
    #[serde(default, rename = "myjoinmini_out", deserialize_with = "wire::list")]
    pub left: Vec<MiniMembership>,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct MiniMembership {
    #[serde(alias = "gall_id")]
    pub id: GalleryId,
    #[serde(alias = "gall_koname")]
    pub title: String,
    #[serde(default, rename = "gall_hide", deserialize_with = "wire::number")]
    pub visibility: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct JoinQuestion {
    #[serde(deserialize_with = "wire::boolean")]
    pub result: bool,
    #[serde(default, rename = "join_question", deserialize_with = "wire::text")]
    pub question: String,
}
