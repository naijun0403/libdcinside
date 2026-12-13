use super::wire;
use crate::{CommentId, GalleryId, PostId};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct MutationResult {
    #[serde(deserialize_with = "wire::boolean")]
    pub result: bool,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub cause: Option<String>,
    #[serde(default, alias = "msg", deserialize_with = "wire::optional_text")]
    pub message: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub status: Option<String>,
}

#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PostWriteResult {
    pub id: PostId,
    pub gallery: Option<GalleryId>,
}

impl PostWriteResult {
    pub fn post_id(&self) -> Option<PostId> {
        Some(self.id)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct CommentWriteResult {
    #[serde(deserialize_with = "wire::boolean")]
    pub result: bool,
    #[serde(default, rename = "data", deserialize_with = "optional_comment_id")]
    pub id: Option<CommentId>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub cause: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub word: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub modify_remain: Option<u64>,
}

impl CommentWriteResult {
    pub fn comment_id(&self) -> Option<CommentId> {
        self.id
    }
}

pub(super) fn optional_comment_id<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<CommentId>, D::Error> {
    wire::optional_number(d)?
        .filter(|value| *value != 0)
        .map(CommentId::new)
        .transpose()
        .map_err(serde::de::Error::custom)
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct VoteResult {
    #[serde(deserialize_with = "wire::boolean")]
    pub result: bool,
    #[serde(rename = "cause", deserialize_with = "wire::text")]
    pub cause: String,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub member: Option<u64>,
}

impl VoteResult {
    pub fn count(&self) -> Option<u64> {
        self.cause.parse().ok()
    }
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct ManagementResult {
    #[serde(flatten)]
    pub action: MutationResult,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub state: Option<String>,
}
