use super::{GalleryInfo, HeadText, wire};
use crate::PostId;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct PostList {
    #[serde(rename = "gall_info", deserialize_with = "wire::one_or_many")]
    pub gallery: Vec<GalleryInfo>,
    #[serde(rename = "gall_list", deserialize_with = "wire::list")]
    pub posts: Vec<PostSummary>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub ser_pos: Option<String>,
    #[serde(
        default,
        rename = "pageLastHeadnum",
        deserialize_with = "wire::optional_text"
    )]
    pub last_head_number: Option<String>,
}

impl std::ops::Deref for PostList {
    type Target = [PostSummary];

    fn deref(&self) -> &Self::Target {
        &self.posts
    }
}

impl IntoIterator for PostList {
    type Item = PostSummary;
    type IntoIter = std::vec::IntoIter<PostSummary>;

    fn into_iter(self) -> Self::IntoIter {
        self.posts.into_iter()
    }
}

impl<'a> IntoIterator for &'a PostList {
    type Item = &'a PostSummary;
    type IntoIter = std::slice::Iter<'a, PostSummary>;

    fn into_iter(self) -> Self::IntoIter {
        self.posts.iter()
    }
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct PostSummary {
    #[serde(rename = "no")]
    pub id: PostId,
    #[serde(deserialize_with = "wire::text")]
    pub subject: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub name: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub user_id: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub ip: String,
    #[serde(default, deserialize_with = "wire::number")]
    pub member_icon: u64,
    #[serde(default, rename = "hit", deserialize_with = "wire::number")]
    pub views: u64,
    #[serde(default, rename = "recommend", deserialize_with = "wire::number")]
    pub upvotes: u64,
    #[serde(default, rename = "total_comment", deserialize_with = "wire::number")]
    pub comment_count: u64,
    #[serde(default, deserialize_with = "wire::text")]
    pub date_time: String,
    #[serde(
        default,
        rename = "headtext",
        alias = "head_text",
        deserialize_with = "wire::optional_text"
    )]
    pub head_text: Option<String>,
    #[serde(default, rename = "img_icon", deserialize_with = "wire::boolean")]
    pub has_image: bool,
    #[serde(default, rename = "movie_icon", deserialize_with = "wire::boolean")]
    pub has_movie: bool,
    #[serde(default, rename = "poll_icon", deserialize_with = "wire::boolean")]
    pub has_poll: bool,
    #[serde(default, rename = "ai_icon", deserialize_with = "wire::boolean")]
    pub has_ai: bool,
    #[serde(default, rename = "pum_chk", deserialize_with = "wire::boolean")]
    pub is_repost: bool,
    #[serde(default, rename = "adult_icon", deserialize_with = "wire::boolean")]
    pub is_adult: bool,
    #[serde(default, rename = "fixtop", deserialize_with = "wire::boolean")]
    pub is_pinned: bool,
    #[serde(default, rename = "secret", deserialize_with = "wire::boolean")]
    pub is_secret: bool,
    #[serde(default, rename = "auto_del", deserialize_with = "wire::boolean")]
    pub auto_delete: bool,
    #[serde(default, rename = "del_plan", deserialize_with = "wire::boolean")]
    pub deletion_scheduled: bool,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub spoiler: Option<String>,
    #[serde(default, deserialize_with = "wire::boolean")]
    pub is_spoiler_headtext: bool,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub thumbnail: Option<String>,
    #[serde(
        default,
        rename = "comment_no",
        deserialize_with = "super::action::optional_comment_id"
    )]
    pub matched_comment: Option<crate::CommentId>,
    #[serde(
        default,
        rename = "comment_memo",
        deserialize_with = "wire::optional_text"
    )]
    pub matched_comment_html: Option<String>,
    #[serde(default, rename = "best_chk", deserialize_with = "wire::boolean")]
    pub is_best: bool,
    #[serde(default, rename = "recommend_icon", deserialize_with = "wire::boolean")]
    pub has_recommendation_icon: bool,
    #[serde(default, rename = "voice_icon", deserialize_with = "wire::boolean")]
    pub has_voice: bool,
    #[serde(default, rename = "winnerta_icon", deserialize_with = "wire::boolean")]
    pub has_winnerta: bool,
    #[serde(default, deserialize_with = "wire::number")]
    pub level: u64,
    #[serde(default, rename = "total_voice", deserialize_with = "wire::number")]
    pub voice_count: u64,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub gallercon: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct Post {
    #[serde(rename = "view_info")]
    pub info: PostInfo,
    #[serde(rename = "view_main")]
    pub body: PostBody,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct PostInfo {
    #[serde(rename = "no")]
    pub id: PostId,
    #[serde(deserialize_with = "wire::text")]
    pub subject: String,
    #[serde(default, rename = "galltitle", deserialize_with = "wire::text")]
    pub gallery_title: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub name: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub user_id: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub ip: String,
    #[serde(default, deserialize_with = "wire::number")]
    pub member_icon: u64,
    #[serde(default, rename = "hit", deserialize_with = "wire::number")]
    pub views: u64,
    #[serde(default, rename = "total_comment", deserialize_with = "wire::number")]
    pub comment_count: u64,
    #[serde(default, deserialize_with = "wire::text")]
    pub date_time: String,
    #[serde(default, deserialize_with = "wire::boolean")]
    pub is_minor: bool,
    #[serde(default, deserialize_with = "wire::boolean")]
    pub is_mini: bool,
    #[serde(default, rename = "isNotice", deserialize_with = "wire::boolean")]
    pub is_notice: bool,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub best_chk: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub best_comid: Option<String>,
    #[serde(default, deserialize_with = "wire::number")]
    pub best_comno: u64,
    #[serde(default, deserialize_with = "wire::list")]
    pub head_text: Vec<HeadText>,
    #[serde(default)]
    pub prev_post: Option<AdjacentPost>,
    #[serde(default)]
    pub next_post: Option<AdjacentPost>,
    #[serde(default, deserialize_with = "wire::number")]
    pub category: u64,
    #[serde(default, deserialize_with = "wire::number")]
    pub level: u64,
    #[serde(default, deserialize_with = "wire::text")]
    pub write_type: String,
    #[serde(default, rename = "headtitle", deserialize_with = "wire::text")]
    pub head_title: String,
    #[serde(default, rename = "headid", deserialize_with = "wire::optional_number")]
    pub head_id: Option<u64>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub spoiler: Option<String>,
    #[serde(default, deserialize_with = "wire::boolean")]
    pub is_spoiler_headtext: bool,
    #[serde(
        default,
        rename = "auto_del_time",
        deserialize_with = "wire::optional_text"
    )]
    pub auto_delete_time: Option<String>,
    #[serde(
        default,
        rename = "not_allowed_pum",
        deserialize_with = "wire::boolean"
    )]
    pub disallow_repost: bool,
    #[serde(
        default,
        rename = "gall_nickname",
        deserialize_with = "wire::optional_text"
    )]
    pub gallery_nickname: Option<String>,
    #[serde(
        default,
        rename = "use_txtcon",
        deserialize_with = "wire::optional_boolean"
    )]
    pub text_con_enabled: Option<bool>,
    #[serde(
        default,
        rename = "txtcon_target",
        deserialize_with = "wire::optional_text"
    )]
    pub text_con_target: Option<String>,
    #[serde(
        default,
        rename = "txtcon_limit",
        deserialize_with = "wire::optional_text"
    )]
    pub text_con_limit: Option<String>,
    #[serde(
        default,
        rename = "board_modify_scope",
        deserialize_with = "wire::optional_number"
    )]
    pub modify_scope: Option<u64>,
    #[serde(
        default,
        rename = "board_del_scope",
        deserialize_with = "wire::optional_number"
    )]
    pub delete_scope: Option<u64>,
    #[serde(default, rename = "no_comment", deserialize_with = "wire::boolean")]
    pub comments_disabled: bool,
    #[serde(default, rename = "img_chk", deserialize_with = "wire::boolean")]
    pub has_image: bool,
    #[serde(default, rename = "recommend_chk", deserialize_with = "wire::boolean")]
    pub recommendation_check: bool,
    #[serde(default, rename = "winnerta_chk", deserialize_with = "wire::boolean")]
    pub winnerta_check: bool,
    #[serde(default, rename = "voice_chk", deserialize_with = "wire::boolean")]
    pub voice_check: bool,
    #[serde(default, rename = "realtime_l_chk", deserialize_with = "wire::boolean")]
    pub realtime_check: bool,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub gallercon: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub use_auto_delete: Option<u64>,
    #[serde(default, deserialize_with = "wire::optional_boolean")]
    pub use_list_fix: Option<bool>,
    #[serde(default, deserialize_with = "wire::optional_boolean")]
    pub membership: Option<bool>,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub member_grant: Option<u64>,
    #[serde(
        default,
        rename = "commentDel_scope",
        deserialize_with = "wire::boolean"
    )]
    pub comment_delete_scope: bool,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub prev_link: Option<u64>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub prev_subject: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub next_link: Option<u64>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub next_subject: Option<String>,
}

impl PostInfo {
    pub fn previous(&self) -> Option<AdjacentPost> {
        self.prev_post
            .as_ref()
            .filter(|post| post.id != 0)
            .cloned()
            .or_else(|| {
                self.prev_link.filter(|id| *id != 0).map(|id| AdjacentPost {
                    id,
                    subject: self.prev_subject.clone().unwrap_or_default(),
                })
            })
    }

    pub fn next(&self) -> Option<AdjacentPost> {
        self.next_post
            .as_ref()
            .filter(|post| post.id != 0)
            .cloned()
            .or_else(|| {
                self.next_link.filter(|id| *id != 0).map(|id| AdjacentPost {
                    id,
                    subject: self.next_subject.clone().unwrap_or_default(),
                })
            })
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct AdjacentPost {
    #[serde(default, rename = "no", deserialize_with = "wire::number")]
    pub id: u64,
    #[serde(default, deserialize_with = "wire::text")]
    pub subject: String,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct PostBody {
    /// Sanitize before rendering.
    #[serde(rename = "memo", deserialize_with = "wire::text")]
    pub html: String,
    #[serde(default, rename = "recommend", deserialize_with = "wire::number")]
    pub upvotes: u64,
    #[serde(
        default,
        rename = "recommend_member",
        deserialize_with = "wire::number"
    )]
    pub member_upvotes: u64,
    #[serde(default, rename = "nonrecommend", deserialize_with = "wire::number")]
    pub downvotes: u64,
    #[serde(
        default,
        rename = "nonrecomm_use",
        deserialize_with = "wire::optional_boolean"
    )]
    pub downvotes_enabled: Option<bool>,
    #[serde(default, rename = "pum_cnt", deserialize_with = "wire::number")]
    pub repost_count: u64,
    #[serde(
        default,
        rename = "pum_info",
        deserialize_with = "wire::optional_object"
    )]
    pub repost: Option<Box<RepostInfo>>,
    #[serde(default, rename = "managerskill", deserialize_with = "wire::boolean")]
    pub is_manager: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct RepostInfo {
    #[serde(default, rename = "gall_id", deserialize_with = "wire::optional_text")]
    pub gallery_id: Option<String>,
    #[serde(default, rename = "gall_no", deserialize_with = "wire::optional_text")]
    pub post_no: Option<String>,
    #[serde(
        default,
        rename = "gall_name",
        deserialize_with = "wire::optional_text"
    )]
    pub gallery_title: Option<String>,
    #[serde(
        default,
        rename = "gall_type",
        deserialize_with = "wire::optional_text"
    )]
    pub gallery_type: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub subject: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub nickname: Option<String>,
    #[serde(default, rename = "memo", deserialize_with = "wire::optional_text")]
    pub html: Option<String>,
    #[serde(default, rename = "thumb", deserialize_with = "wire::optional_text")]
    pub thumbnail: Option<String>,
    #[serde(default, rename = "regdate", deserialize_with = "wire::optional_text")]
    pub date_time: Option<String>,
    #[serde(
        default,
        rename = "hit_cnt",
        deserialize_with = "wire::optional_number"
    )]
    pub views: Option<u64>,
    #[serde(
        default,
        rename = "recommend_cnt",
        deserialize_with = "wire::optional_number"
    )]
    pub upvotes: Option<u64>,
    #[serde(
        default,
        rename = "comment_cnt",
        deserialize_with = "wire::optional_number"
    )]
    pub comment_count: Option<u64>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub delete_type: Option<String>,
    #[serde(default, deserialize_with = "wire::boolean")]
    pub is_secret: bool,
}

impl RepostInfo {
    pub fn source(&self) -> Option<(crate::GalleryId, PostId)> {
        let gallery = self.gallery_id.as_deref()?.parse().ok()?;
        let post = PostId::new(self.post_no.as_deref()?.parse().ok()?).ok()?;
        Some((gallery, post))
    }
}

#[derive(Clone, Deserialize)]
#[cfg_attr(
    not(feature = "raw"),
    expect(
        dead_code,
        reason = "extra response fields are only read by raw API consumers"
    )
)]
pub struct EditPostInfo {
    #[serde(deserialize_with = "wire::boolean")]
    pub result: bool,
    #[serde(rename = "gall_id")]
    pub gallery: crate::GalleryId,
    #[serde(rename = "gall_no")]
    pub id: PostId,
    #[serde(default, deserialize_with = "wire::text")]
    pub subject: String,
    #[serde(deserialize_with = "wire::maps")]
    pub memo: Vec<std::collections::BTreeMap<String, String>>,
    #[serde(default, deserialize_with = "wire::list")]
    pub head_text: Vec<HeadText>,
    #[serde(default, deserialize_with = "wire::maps")]
    pub file: Vec<std::collections::BTreeMap<String, String>>,
    #[serde(default, deserialize_with = "wire::maps")]
    pub poll: Vec<std::collections::BTreeMap<String, String>>,
    #[serde(default, deserialize_with = "wire::maps")]
    pub aivote: Vec<std::collections::BTreeMap<String, String>>,
    #[serde(default, deserialize_with = "wire::maps")]
    pub movie: Vec<std::collections::BTreeMap<String, String>>,
    #[serde(default, rename = "aiImg", deserialize_with = "wire::maps")]
    pub ai_images: Vec<std::collections::BTreeMap<String, String>>,
    #[serde(rename = "fix", deserialize_with = "wire::boolean")]
    pub fixed: bool,
    #[serde(deserialize_with = "wire::boolean")]
    pub secret: bool,
    #[serde(default, rename = "file_cnt", deserialize_with = "wire::number")]
    pub file_limit: u64,
    #[serde(
        default,
        rename = "file_size",
        deserialize_with = "wire::optional_number"
    )]
    pub file_size: Option<u64>,
    #[serde(
        default,
        rename = "auto_del_time",
        deserialize_with = "wire::optional_text"
    )]
    pub auto_delete_time: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_boolean")]
    pub use_ai_write: Option<bool>,
    #[serde(default, deserialize_with = "wire::optional_boolean")]
    pub is_manager_headtext: Option<bool>,
    #[serde(default, deserialize_with = "wire::optional_boolean")]
    pub use_realtime_best_exclusion: Option<bool>,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub headid: Option<u64>,
}

impl std::fmt::Debug for EditPostInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditPostInfo")
            .field("gallery", &self.gallery)
            .field("id", &self.id)
            .field("blocks", &self.memo.len())
            .field("fixed", &self.fixed)
            .field("secret", &self.secret)
            .finish_non_exhaustive()
    }
}
