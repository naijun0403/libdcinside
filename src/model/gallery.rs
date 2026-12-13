use super::wire;
use crate::GalleryId;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GalleryKind {
    Major,
    Minor,
    Mini,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct Gallery {
    #[serde(alias = "gall_id")]
    pub id: GalleryId,
    #[serde(default, alias = "gall_koname", deserialize_with = "wire::text")]
    pub title: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub gall_type: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct HeadText {
    #[serde(default, rename = "no", deserialize_with = "wire::number")]
    pub id: u64,
    #[serde(default, deserialize_with = "wire::text")]
    pub name: String,
    #[serde(default, deserialize_with = "wire::number")]
    pub level: u64,
    #[serde(default, deserialize_with = "wire::boolean")]
    pub selected: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct GalleryInfo {
    #[serde(rename = "gall_title", deserialize_with = "wire::text")]
    pub title: String,
    #[serde(default, deserialize_with = "wire::number")]
    pub category: u64,
    #[serde(default, rename = "file_cnt", deserialize_with = "wire::number")]
    pub file_count: u64,
    #[serde(default, deserialize_with = "wire::number")]
    pub file_size: u64,
    #[serde(default, deserialize_with = "wire::boolean")]
    pub no_write: bool,
    #[serde(default, deserialize_with = "wire::optional_boolean")]
    pub captcha: Option<bool>,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub code_count: Option<u64>,
    #[serde(default, deserialize_with = "wire::boolean")]
    pub is_minor: bool,
    #[serde(default, deserialize_with = "wire::boolean")]
    pub is_mini: bool,
    #[serde(default, rename = "managerskill", deserialize_with = "wire::boolean")]
    pub is_manager: bool,
    #[serde(default, deserialize_with = "wire::optional_boolean")]
    pub membership: Option<bool>,
    #[serde(default, deserialize_with = "wire::optional_boolean")]
    pub member_join: Option<bool>,
    #[serde(
        default,
        rename = "profile_img",
        deserialize_with = "wire::optional_text"
    )]
    pub profile_image: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub total_member: Option<u64>,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub use_auto_delete: Option<u64>,
    #[serde(default, deserialize_with = "wire::optional_boolean")]
    pub use_list_fix: Option<bool>,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub notify_recent: Option<u64>,
    #[serde(default, rename = "relation_gall", deserialize_with = "wire::map")]
    pub related_galleries: std::collections::BTreeMap<String, String>,
    #[serde(default, deserialize_with = "wire::list")]
    pub head_text: Vec<HeadText>,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct MinorGalleryInfo {
    pub id: GalleryId,
    #[serde(rename = "ko_name", deserialize_with = "wire::text")]
    pub title: String,
    #[serde(default, rename = "img", deserialize_with = "wire::optional_text")]
    pub image_url: Option<String>,
    #[serde(default, rename = "mgallery_desc", deserialize_with = "wire::text")]
    pub description: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub master_id: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub master_name: String,
    #[serde(default, deserialize_with = "wire::list")]
    pub submanager: Vec<Manager>,
    #[serde(default, rename = "create_dt", deserialize_with = "wire::text")]
    pub created_at: String,
    #[serde(default, rename = "cate_name", deserialize_with = "wire::text")]
    pub category_name: String,
    #[serde(default)]
    pub mini: Option<MiniGalleryInfo>,
    #[serde(default, rename = "new", deserialize_with = "wire::boolean")]
    pub is_new: bool,
    #[serde(default, deserialize_with = "wire::text")]
    pub hot_state: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub total_count: String,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct Manager {
    #[serde(deserialize_with = "wire::text")]
    pub id: String,
    #[serde(deserialize_with = "wire::text")]
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct MiniGalleryInfo {
    #[serde(default, rename = "gall_hide", deserialize_with = "wire::number")]
    pub hide: u64,
    #[serde(default, deserialize_with = "wire::number")]
    pub total_member: u64,
    #[serde(default, deserialize_with = "wire::number")]
    pub member_limit: u64,
    #[serde(default, rename = "member_ok", deserialize_with = "wire::boolean")]
    pub is_member: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RankingItem {
    pub gallery: GalleryId,
    pub title: String,
    pub url: String,
    pub rank: u64,
    pub change: i64,
    pub direction: RankDirection,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RankDirection {
    Up,
    Down,
    Same,
    Unknown(String),
}
