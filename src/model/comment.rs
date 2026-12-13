use super::{PostInfo, wire};
use crate::CommentId;
use serde::Deserialize;

#[derive(Clone, Debug, Default)]
pub struct CommentContext {
    pub board_id: String,
    pub best_check: Option<String>,
    pub best_comment_id: Option<String>,
    pub best_comment_no: u64,
    pub use_gallery_nickname: bool,
}

impl From<&PostInfo> for CommentContext {
    fn from(value: &PostInfo) -> Self {
        Self {
            board_id: value.user_id.clone(),
            best_check: value.best_chk.clone(),
            best_comment_id: value.best_comid.clone(),
            best_comment_no: value.best_comno,
            use_gallery_nickname: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct CommentPage {
    #[serde(deserialize_with = "wire::number")]
    pub total_comment: u64,
    #[serde(default, deserialize_with = "wire::number")]
    pub total_page: u64,
    #[serde(default, rename = "re_page", deserialize_with = "wire::number")]
    pub page: u64,
    #[serde(rename = "comment_list", deserialize_with = "wire::list")]
    pub comments: Vec<Comment>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(from = "CommentWire")]
#[non_exhaustive]
pub struct Comment {
    pub id: CommentId,
    pub name: String,
    pub user_id: String,
    pub level: Option<String>,
    pub nonuser_num: Option<String>,
    pub ip: Option<String>,
    pub member_icon: u64,
    /// Sanitize before rendering.
    pub html: String,
    pub dccon: Option<String>,
    pub dccon_type: Option<String>,
    pub dccon_detail_idx: u64,
    pub second_dccon_detail_idx: Option<u64>,
    pub voice_url: Option<String>,
    pub mention: Option<CommentMention>,
    pub text_con: Option<TextConStyle>,
    pub double_con: Vec<CommentCon>,
    pub date_time: String,
    pub is_reply: bool,
    pub is_delete_flag: Option<String>,
    pub delete_scope: Option<u64>,
    pub comment_delete_scope: Option<bool>,
    pub can_modify: bool,
    pub modify_remain: Option<u64>,
    pub is_modified: bool,
    pub gallercon: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct CommentMention {
    #[serde(default, deserialize_with = "wire::text")]
    pub name: String,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub target_no: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub number: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub ip: Option<String>,
    #[serde(default, deserialize_with = "wire::boolean")]
    pub is_user: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TextConStyle {
    #[serde(default, rename = "bg_color", deserialize_with = "wire::text")]
    pub background: String,
    #[serde(default, rename = "font_color", deserialize_with = "wire::text")]
    pub foreground: String,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct CommentCon {
    #[serde(rename = "type", deserialize_with = "wire::text")]
    pub kind: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub memo: String,
    #[serde(flatten)]
    pub style: TextConStyle,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub dccon: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub dccon_mp4: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub dccon_detail_idx: Option<u64>,
}

#[derive(Deserialize)]
struct CommentWire {
    #[serde(rename = "comment_no")]
    id: CommentId,
    #[serde(default, deserialize_with = "wire::text")]
    name: String,
    #[serde(default, deserialize_with = "wire::text")]
    user_id: String,
    #[serde(default, deserialize_with = "wire::optional_text")]
    level: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    nonuser_num: Option<String>,
    #[serde(
        default,
        rename = "ipData",
        alias = "ip",
        deserialize_with = "wire::optional_text"
    )]
    ip: Option<String>,
    #[serde(default, deserialize_with = "wire::number")]
    member_icon: u64,
    #[serde(default, rename = "comment_memo", deserialize_with = "wire::text")]
    html: String,
    #[serde(default, deserialize_with = "wire::optional_text")]
    dccon: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    dccon_type: Option<String>,
    #[serde(default, deserialize_with = "dccon_ids")]
    dccon_detail_idx: (u64, Option<u64>),
    #[serde(default, rename = "voice", deserialize_with = "wire::optional_text")]
    voice_url: Option<String>,
    #[serde(default, deserialize_with = "wire::optional_object")]
    mention: Option<CommentMention>,
    #[serde(default, rename = "txtcon", deserialize_with = "wire::optional_object")]
    text_con: Option<TextConStyle>,
    #[serde(default, deserialize_with = "wire::list")]
    double_con: Vec<CommentCon>,
    #[serde(
        default,
        rename = "del_scope",
        deserialize_with = "wire::optional_number"
    )]
    delete_scope: Option<u64>,
    #[serde(
        default,
        rename = "commentDel_scope",
        deserialize_with = "wire::optional_boolean"
    )]
    comment_delete_scope: Option<bool>,
    #[serde(default, deserialize_with = "wire::text")]
    date_time: String,
    #[serde(default, rename = "under_step", deserialize_with = "wire::boolean")]
    is_reply: bool,
    #[serde(default, deserialize_with = "wire::optional_text")]
    is_delete_flag: Option<String>,
    #[serde(default, rename = "modify_scope", deserialize_with = "wire::boolean")]
    can_modify: bool,
    #[serde(default, deserialize_with = "wire::optional_number")]
    modify_remain: Option<u64>,
    #[serde(default, deserialize_with = "wire::boolean")]
    is_modified: bool,
    #[serde(default, deserialize_with = "wire::optional_text")]
    gallercon: Option<String>,
}

fn dccon_ids<'de, D: serde::Deserializer<'de>>(d: D) -> Result<(u64, Option<u64>), D::Error> {
    use serde::de::Error;
    let value = wire::text(d)?;
    if value.is_empty() || value == "-1" {
        return Ok((0, None));
    }
    let (first, second) = match value.split_once('|') {
        Some((first, second)) => (first, Some(second)),
        None => (value.as_str(), None),
    };
    let parse = |id: &str| {
        id.parse()
            .map_err(|_| D::Error::custom("invalid comment dccon id"))
    };
    Ok((
        parse(first)?,
        second.filter(|id| !id.is_empty()).map(parse).transpose()?,
    ))
}

impl From<CommentWire> for Comment {
    fn from(value: CommentWire) -> Self {
        Self {
            id: value.id,
            name: value.name,
            user_id: value.user_id,
            level: value.level,
            nonuser_num: value.nonuser_num,
            ip: value.ip,
            member_icon: value.member_icon,
            html: value.html,
            dccon: value.dccon,
            dccon_type: value.dccon_type,
            dccon_detail_idx: value.dccon_detail_idx.0,
            second_dccon_detail_idx: value.dccon_detail_idx.1,
            voice_url: value.voice_url,
            mention: value.mention,
            text_con: value.text_con,
            double_con: value.double_con,
            date_time: value.date_time,
            is_reply: value.is_reply,
            is_delete_flag: value.is_delete_flag,
            delete_scope: value.delete_scope,
            comment_delete_scope: value.comment_delete_scope,
            can_modify: value.can_modify,
            modify_remain: value.modify_remain,
            is_modified: value.is_modified,
            gallercon: value.gallercon,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct CommentEditInfo {
    #[serde(deserialize_with = "wire::boolean")]
    pub result: bool,
    #[serde(rename = "memo", deserialize_with = "wire::text")]
    pub text: String,
    #[serde(default, deserialize_with = "wire::optional_number")]
    pub modify_remain: Option<u64>,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub cause: Option<String>,
}
