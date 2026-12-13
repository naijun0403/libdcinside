use super::{Endpoint, field, json_output, optional};
use crate::{
    CommentId, Context, Error, GalleryId, PostId, Result, SecretString,
    http::Request,
    model::{ManagementResult, MutationResult},
};

#[derive(Clone, Copy, Debug)]
pub enum PostManagement {
    HeadText(u64),
    ToggleNotice,
    ToggleRecommended,
}

#[derive(Clone, Debug)]
pub struct ManagePost {
    pub gallery: GalleryId,
    pub post: PostId,
    pub action: PostManagement,
}

impl Endpoint for ManagePost {
    json_output!(ManagementResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        super::member(cx, &mut fields)?;
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "no", self.post);
        let mode = match self.action {
            PostManagement::HeadText(id) => {
                field(&mut fields, "headtxt_no", id);
                "headtext"
            }
            PostManagement::ToggleNotice => "notify",
            PostManagement::ToggleRecommended => "recommend",
        };
        field(&mut fields, "mode", mode);
        super::form(cx, "api/_manager_request.php", fields)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub enum BlockReason {
    Obscene,
    Advertisement,
    Abuse,
    Spam,
    Piracy,
    Defamation,
    #[default]
    Custom,
}

impl BlockReason {
    pub const fn code(self) -> u8 {
        match self {
            Self::Obscene => 1,
            Self::Advertisement => 2,
            Self::Abuse => 3,
            Self::Spam => 4,
            Self::Piracy => 5,
            Self::Defamation => 6,
            Self::Custom => 7,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BlockOptions {
    /// If set, the block targets the comment author instead of the post author.
    pub comment: Option<CommentId>,
    pub hours: u32,
    pub reason: BlockReason,
    pub memo: String,
    pub csrf_token: Option<SecretString>,
}

impl Default for BlockOptions {
    fn default() -> Self {
        Self {
            comment: None,
            hours: 1,
            reason: BlockReason::Custom,
            memo: "사유 없음".into(),
            csrf_token: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BlockUser {
    pub gallery: GalleryId,
    pub post: PostId,
    pub options: BlockOptions,
}

impl Endpoint for BlockUser {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        let confirm_id = cx.confirm_id().ok_or(Error::AuthenticationRequired)?;
        if self.options.hours == 0 {
            return Err(Error::InvalidInput {
                field: "block hours",
                reason: "must be greater than zero",
            });
        }
        let mut fields = Vec::new();
        field(&mut fields, "app_id", cx.app_id()?);
        field(&mut fields, "confirm_id", confirm_id);
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "no", self.post);
        field(&mut fields, "avoid_hour", self.options.hours);
        field(&mut fields, "avoid_category", self.options.reason.code());
        field(
            &mut fields,
            "_token",
            self.options
                .csrf_token
                .as_ref()
                .map_or("", SecretString::expose),
        );
        if matches!(self.options.reason, BlockReason::Custom) {
            field(&mut fields, "avoid_memo", &self.options.memo);
        }
        optional(&mut fields, "comment_no", self.options.comment);
        Ok(super::urlencoded(
            cx.endpoints.mobile("api/minor_avoid"),
            fields,
        ))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RestrictionDeadline(String);

impl RestrictionDeadline {
    pub fn new(year: u16, month: u8, day: u8, hour: u8, minute: u8) -> Result<Self> {
        if !crate::model::valid_local_minute(year, month, day, hour, minute) {
            return Err(Error::InvalidInput {
                field: "restriction deadline",
                reason: "invalid local date or time",
            });
        }
        Ok(Self(format!(
            "{year:04}.{month:02}.{day:02} {hour:02}:{minute:02}"
        )))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ImageRestrictionTarget {
    AllGuests,
    Proxy,
    Cellular,
    ProxyAndCellular,
}

impl ImageRestrictionTarget {
    fn value(self) -> &'static str {
        match self {
            Self::AllGuests => "A",
            Self::Proxy => "P",
            Self::Cellular => "M",
            Self::ProxyAndCellular => "P,M",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct GuestRestrictions {
    pub proxy_until: Option<RestrictionDeadline>,
    pub cellular_until: Option<RestrictionDeadline>,
    pub image: Option<(RestrictionDeadline, ImageRestrictionTarget)>,
}

#[derive(Clone, Debug)]
pub struct RestrictGuests {
    pub gallery: GalleryId,
    pub restrictions: GuestRestrictions,
}

impl Endpoint for RestrictGuests {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        let confirm_id = cx.confirm_id().ok_or(Error::AuthenticationRequired)?;
        let mut fields = Vec::new();
        field(&mut fields, "app_id", cx.app_id()?);
        field(&mut fields, "confirm_id", confirm_id);
        optional(
            &mut fields,
            "proxyDate",
            self.restrictions
                .proxy_until
                .as_ref()
                .map(RestrictionDeadline::as_str),
        );
        optional(
            &mut fields,
            "mobileDate",
            self.restrictions
                .cellular_until
                .as_ref()
                .map(RestrictionDeadline::as_str),
        );
        if let Some((deadline, target)) = &self.restrictions.image {
            field(&mut fields, "imgDate", deadline.as_str());
            field(&mut fields, "imgStatus", target.value());
        }
        Ok(super::urlencoded(
            cx.endpoints
                .mobile(&format!("management/minor/nomember/{}", self.gallery)),
            fields,
        ))
    }
}

pub fn management_link(cx: &Context, gallery: &GalleryId) -> Result<url::Url> {
    let confirm = cx.confirm_id().ok_or(Error::AuthenticationRequired)?;
    let mut url = cx
        .endpoints
        .mobile(&format!("management/minor/main/{}", gallery.unprefixed()));
    url.query_pairs_mut()
        .append_pair("app_id", cx.app_id()?)
        .append_pair("confirm_id", confirm);
    Ok(url)
}

pub fn block_user_link(
    cx: &Context,
    gallery: &GalleryId,
    post: PostId,
    comment: Option<CommentId>,
) -> Result<url::Url> {
    let confirm = cx.confirm_id().ok_or(Error::AuthenticationRequired)?;
    let mut url = cx.endpoints.mobile("api/minor_avoid");
    url.query_pairs_mut()
        .append_pair("app_id", cx.app_id()?)
        .append_pair("confirm_id", confirm)
        .append_pair("id", gallery.as_str())
        .append_pair("no", &post.to_string());
    if let Some(comment) = comment {
        url.query_pairs_mut()
            .append_pair("comment_no", &comment.to_string());
    }
    Ok(url)
}
