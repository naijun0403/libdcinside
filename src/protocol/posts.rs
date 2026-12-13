use super::{Endpoint, field, json_output, optional};
#[cfg(feature = "raw")]
pub use crate::model::{
    ContentBlock, PostDraft, PostEditState, PostPrivacy, PostSettings, decode_html_entities,
    text_to_html,
};
#[cfg(not(feature = "raw"))]
use crate::model::{ContentBlock, PostDraft, PostPrivacy, text_to_html};
use crate::{
    Context, GalleryId, Page, PostId, Result, SecretString,
    http::{Body, Request},
    model::{
        ActionResult, EditPostInfo, MutationResult, Post, PostList, PostWriteResult, VoteResult,
    },
};

#[derive(Clone, Copy, Debug, Default)]
pub enum SearchField {
    #[default]
    SubjectAndContent,
    Subject,
    Content,
    Name,
    Comment,
    Date,
}

impl SearchField {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SubjectAndContent => "subject_m",
            Self::Subject => "subject",
            Self::Content => "memo",
            Self::Name => "name",
            Self::Comment => "comment",
            Self::Date => "date",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PostSearch {
    pub keyword: String,
    pub field: SearchField,
}
impl PostSearch {
    #[cfg(feature = "raw")]
    pub fn new(keyword: impl Into<String>) -> Self {
        Self {
            keyword: keyword.into(),
            field: SearchField::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub enum ListFilter {
    #[default]
    All,
    Recommended,
    Notice,
}

#[derive(Clone, Debug, Default)]
pub struct PostListOptions {
    pub page: Page,
    pub search: Option<PostSearch>,
    pub filter: ListFilter,
    pub head_id: Option<u64>,
    pub search_position: Option<String>,
    pub last_head_number: Option<String>,
    pub date: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ListPosts {
    pub gallery: GalleryId,
    pub options: PostListOptions,
}

impl Endpoint for ListPosts {
    type Output = PostList;

    fn decode(&self, body: &[u8]) -> Result<PostList> {
        let mut value = super::single(body)?;
        let gallery = &value["gall_info"];
        let position = gallery
            .as_array()
            .and_then(|a| a.first())
            .unwrap_or(gallery)
            .get("ser_pos")
            .cloned();
        let head = value["gall_list"]
            .as_array()
            .and_then(|a| a.last())
            .and_then(|post| post.get("headnum"))
            .cloned();
        for (field, fallback) in [("ser_pos", position), ("pageLastHeadnum", head)] {
            if value[field].is_null() || value[field] == "" {
                if let Some(cursor) = fallback {
                    value[field] = cursor;
                }
            }
        }
        Ok(serde_json::from_value(value)?)
    }

    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "page", self.options.page);
        optional(&mut fields, "confirm_id", cx.confirm_id());
        if let Some(search) = &self.options.search {
            if !search.keyword.trim().is_empty() {
                field(&mut fields, "s_type", search.field.as_str());
                field(&mut fields, "serVal", &search.keyword);
            }
        }
        match self.options.filter {
            ListFilter::All => {}
            ListFilter::Recommended => field(&mut fields, "recommend", 1),
            ListFilter::Notice => field(&mut fields, "notice", 1),
        }
        optional(&mut fields, "headid", self.options.head_id);
        optional(
            &mut fields,
            "ser_pos",
            self.options.search_position.as_deref(),
        );
        optional(
            &mut fields,
            "pageLastHeadnum",
            self.options.last_head_number.as_deref(),
        );
        optional(&mut fields, "date", self.options.date.as_deref());
        super::read(cx, "api/gall_list_new.php", fields)
    }
}

#[derive(Clone, Debug, Default)]
pub struct PostReadOptions {
    pub permission_password: Option<SecretString>,
    pub head_id: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct ReadPost {
    pub gallery: GalleryId,
    pub post: PostId,
    pub options: PostReadOptions,
}

impl Endpoint for ReadPost {
    type Output = Post;
    fn decode(&self, body: &[u8]) -> Result<Post> {
        let value = super::single(body)?;
        if value["view_info"]["gall_id"].as_str().is_some_and(|id| {
            !id.is_empty() && id != self.gallery.as_str() && id != self.gallery.unprefixed()
        }) {
            return Err(crate::Error::Protocol(
                "post belongs to a different gallery",
            ));
        }
        let post: Post = serde_json::from_value(value)?;
        if post.info.id != self.post {
            return Err(crate::Error::Protocol(
                "post identifier does not match the request",
            ));
        }
        Ok(post)
    }
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "no", self.post);
        optional(&mut fields, "confirm_id", cx.confirm_id());
        optional(
            &mut fields,
            "permission_pw",
            self.options
                .permission_password
                .as_ref()
                .map(SecretString::expose),
        );
        optional(&mut fields, "headid", self.options.head_id);
        optional(&mut fields, "client_id", cx.client_token());
        super::read(cx, "api/gall_view_new.php", fields)
    }
}

#[derive(Clone, Debug)]
pub struct WritePost {
    pub gallery: GalleryId,
    pub draft: PostDraft,
    /// `None` publishes a new post.
    pub edit: Option<PostId>,
}

impl Endpoint for WritePost {
    type Output = PostWriteResult;
    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let reply: ActionResult = super::decode(body)?;
        let id = reply.post_id().or(self.edit).ok_or(crate::Error::Protocol(
            "post response is missing its identifier",
        ))?;
        let gallery = reply.id.map(GalleryId::new).transpose()?;
        Ok(PostWriteResult { id, gallery })
    }
    fn request(&self, cx: &Context) -> Result<Request> {
        self.prepare(cx, false)
    }
}

impl WritePost {
    pub(crate) fn validate_with_poll(&self, cx: &Context) -> Result<()> {
        self.prepare(cx, true).map(drop)
    }

    fn prepare(&self, cx: &Context, pending_poll: bool) -> Result<Request> {
        if self.draft.subject.trim().is_empty() || (!pending_poll && self.draft.content.is_empty())
        {
            return Err(crate::Error::InvalidInput {
                field: "post",
                reason: "subject and content are required",
            });
        }
        let original_images = if let Some(post) = self.edit {
            let state = self.draft.edit_state.as_ref().ok_or(crate::Error::InvalidInput { field: "post edit", reason: "create the draft with EditPostInfo::into_draft to preserve existing state" })?;
            if state.gallery != self.gallery || state.post != post {
                return Err(crate::Error::InvalidInput {
                    field: "post edit",
                    reason: "edit state belongs to another post",
                });
            }
            if self.draft.settings.fixed.is_none() || self.draft.settings.privacy.is_none() {
                return Err(crate::Error::InvalidInput {
                    field: "post edit settings",
                    reason: "preserve or explicitly replace the existing fixed and secret settings",
                });
            }
            state.image_slots
        } else {
            if self.draft.edit_state.is_some() {
                return Err(crate::Error::InvalidInput {
                    field: "post draft",
                    reason: "an edit draft cannot create a new post",
                });
            }
            0
        };
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "app_id", cx.app_id()?);
        field(
            &mut fields,
            "mode",
            if self.edit.is_some() {
                "modify"
            } else {
                "write"
            },
        );
        optional(&mut fields, "no", self.edit);
        field(
            &mut fields,
            "subject",
            super::percent_encode(&self.draft.subject),
        );
        let settings = &self.draft.settings;
        field(&mut fields, "is_quick", u8::from(settings.quick));
        field(
            &mut fields,
            "use_gall_nickname",
            u8::from(settings.use_gallery_nickname),
        );
        field(
            &mut fields,
            "not_allowed_pum",
            u8::from(settings.disallow_repost),
        );
        if settings.exclude_from_realtime_best {
            if self.edit.is_some() {
                return Err(crate::Error::InvalidInput {
                    field: "real-time best exclusion",
                    reason: "only available when creating a post",
                });
            }
            field(&mut fields, "realtime_best_exclusion_requested", 1);
        }
        if let Some(fixed) = self.draft.settings.fixed {
            field(&mut fields, "fix", if fixed { "true" } else { "" });
        } else if self.edit.is_none() {
            field(&mut fields, "fix", "");
        }
        match &self.draft.settings.privacy {
            Some(PostPrivacy::Secret(password)) => {
                if self.edit.is_none()
                    && password
                        .as_ref()
                        .is_none_or(|password| password.expose().is_empty())
                {
                    return Err(crate::Error::InvalidInput {
                        field: "secret post",
                        reason: "a new secret post requires a password",
                    });
                }
                field(&mut fields, "secret_use", 1);
                optional(
                    &mut fields,
                    "secret_password",
                    password.as_ref().map(SecretString::expose),
                );
            }
            Some(PostPrivacy::Public) => field(&mut fields, "secret_use", 0),
            None if self.edit.is_none() => field(&mut fields, "secret_use", 0),
            None => {}
        }
        if self.edit.is_none() {
            field(
                &mut fields,
                "write_movie",
                u8::from(
                    self.draft
                        .content
                        .iter()
                        .any(|block| matches!(block, ContentBlock::Movie(_))),
                ),
            );
        }
        if let Some(state) = &self.draft.edit_state {
            let mut deleted = state.deleted_images.clone();
            deleted.sort_unstable();
            deleted.dedup();
            for (slot, hash) in &state.image_hashes {
                if deleted.binary_search(slot).is_err() {
                    field(&mut fields, &format!("phash[{slot}]"), hash);
                }
            }
            for (index, slot) in deleted.into_iter().enumerate() {
                if slot >= state.image_slots {
                    return Err(crate::Error::InvalidInput {
                        field: "deleted image",
                        reason: "unknown existing image slot",
                    });
                }
                field(&mut fields, &format!("file_del_img[{index}]"), slot);
            }
        }
        super::writer(cx, &mut fields, Some("name"), "password", true)?;
        super::token(cx, &mut fields);
        optional(
            &mut fields,
            "code",
            self.draft.captcha.as_ref().map(SecretString::expose),
        );
        if let Some(head) = &self.draft.head {
            field(&mut fields, "head_name", &head.name);
            field(&mut fields, "head_no", head.id);
        }
        let mut files = Vec::new();
        let mut movie_index = 0;
        let mut ai_image_index = 0;
        let mut has_poll = pending_poll;
        let mut has_ai_poll = false;
        for (index, block) in self.draft.content.iter().enumerate() {
            let value = match block {
                ContentBlock::Text(text) => super::percent_encode(&text_to_html(text)),
                ContentBlock::Html(html) => encode_html_block(html),
                ContentBlock::Image(image) => {
                    image.validate()?;
                    if !image.content_type.starts_with("image/") {
                        return Err(crate::Error::InvalidInput {
                            field: "image",
                            reason: "expected an image MIME type",
                        });
                    }
                    let image_index = original_images.checked_add(files.len() as u64).ok_or(
                        crate::Error::InvalidInput {
                            field: "image slot",
                            reason: "too many images",
                        },
                    )?;
                    files.push(image.part(format!("upload[{image_index}]")));
                    format!("Dc_App_Img_{image_index}")
                }
                ContentBlock::ExistingImage(slot) => {
                    if self.edit.is_none()
                        || *slot >= original_images
                        || self
                            .draft
                            .edit_state
                            .as_ref()
                            .is_some_and(|state| state.deleted_images.contains(slot))
                    {
                        return Err(crate::Error::InvalidInput {
                            field: "existing image",
                            reason: "slot is missing or marked for deletion",
                        });
                    }
                    format!("Dc_App_Img_{slot}")
                }
                ContentBlock::Movie(movie) => {
                    field(
                        &mut fields,
                        &format!("movie_data[{movie_index}]"),
                        movie.form_value(),
                    );
                    let marker = format!("Dc_App_Movie_{movie_index}");
                    movie_index += 1;
                    marker
                }
                ContentBlock::ExistingMovie(movie) => {
                    if movie.gallery != self.gallery || self.edit != Some(movie.post) {
                        return Err(crate::Error::InvalidInput {
                            field: "existing movie",
                            reason: "movie belongs to another post",
                        });
                    }
                    field(
                        &mut fields,
                        &format!("movie_data[{movie_index}]"),
                        movie.form_value()?,
                    );
                    let marker = format!("Dc_App_Movie_{movie_index}");
                    movie_index += 1;
                    marker
                }
                ContentBlock::Poll(poll) => {
                    poll.validate_attachment(&self.gallery, self.edit)?;
                    if std::mem::replace(&mut has_poll, true) {
                        return Err(crate::Error::InvalidInput {
                            field: "poll",
                            reason: "only one poll can be attached to a post",
                        });
                    }
                    field(&mut fields, "vote", poll.confirmation.expose());
                    "Dc_App_Vote".into()
                }
                ContentBlock::AiPoll(poll) => {
                    poll.validate_attachment(&self.gallery, self.edit)?;
                    if std::mem::replace(&mut has_ai_poll, true) {
                        return Err(crate::Error::InvalidInput {
                            field: "AI poll",
                            reason: "only one AI poll can be attached to a post",
                        });
                    }
                    field(&mut fields, "aivote", poll.key.expose());
                    "Dc_App_AiVote".into()
                }
                ContentBlock::AiImage(image) => {
                    image.validate()?;
                    field(
                        &mut fields,
                        &format!("aiImg[{ai_image_index}][img]"),
                        &image.image,
                    );
                    field(
                        &mut fields,
                        &format!("aiImg[{ai_image_index}][hide_prompt]"),
                        u8::from(image.hide_prompt),
                    );
                    optional(
                        &mut fields,
                        &format!("aiImg[{ai_image_index}][ct_img]"),
                        image.content_image.as_deref(),
                    );
                    let marker = format!("Dc_App_Ai_{ai_image_index}");
                    ai_image_index += 1;
                    marker
                }
                ContentBlock::AutoImage(id) => format!("Dc_App_zzal_{id}"),
                ContentBlock::Dccon { html, detail_id } => {
                    if html.trim().is_empty() || *detail_id == 0 {
                        return Err(crate::Error::InvalidInput {
                            field: "dccon",
                            reason: "image tag and detail id are required",
                        });
                    }
                    field(&mut fields, &format!("detail_idx[{index}]"), detail_id);
                    encode_html_block(html)
                }
                ContentBlock::DcconPair { html, detail_ids } => {
                    if html.trim().is_empty() || detail_ids.contains(&0) {
                        return Err(crate::Error::InvalidInput {
                            field: "dccon pair",
                            reason: "image tags and two detail ids are required",
                        });
                    }
                    field(
                        &mut fields,
                        &format!("detail_idx[{index}]"),
                        format!("{}|dccon|{}", detail_ids[0], detail_ids[1]),
                    );
                    encode_html_block(html)
                }
            };
            field(&mut fields, &format!("memo_block[{index}]"), value);
        }
        let mut request = super::multipart(cx.endpoints.upload("_app_write_api.php"), fields);
        if let Body::Multipart { files: target, .. } = &mut request.body {
            *target = files;
        }
        Ok(request)
    }
}

fn encode_html_block(html: &str) -> String {
    use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
    if html.starts_with("{{_OG_START::") || html.contains("dc-external-video") {
        const SPECIAL: &AsciiSet = &NON_ALPHANUMERIC
            .remove(b'-')
            .remove(b'_')
            .remove(b'.')
            .remove(b'*')
            .remove(b'~')
            .remove(b':')
            .remove(b'/')
            .remove(b'?')
            .remove(b'=')
            .remove(b'&')
            .remove(b',')
            .remove(b'!')
            .remove(b'$')
            .remove(b'\'')
            .remove(b'(')
            .remove(b')')
            .remove(b';')
            .remove(b'@');
        utf8_percent_encode(html, SPECIAL).to_string()
    } else {
        super::percent_encode(html).replace("%0A", "\n")
    }
}

#[derive(Clone, Debug)]
pub struct RecommendHit {
    pub gallery: GalleryId,
    pub post: PostId,
}

impl Endpoint for RecommendHit {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "no", self.post);
        optional(&mut fields, "confirm_id", cx.confirm_id());
        field(&mut fields, "app_id", cx.app_id()?);
        Ok(super::multipart(
            cx.endpoints.app("api/hit_recommend"),
            fields,
        ))
    }
}

pub fn post_report_link(cx: &Context, gallery: &GalleryId, post: PostId) -> Result<url::Url> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let mut target = cx.endpoints.mobile("api/report.php");
    target
        .query_pairs_mut()
        .append_pair("app_id", cx.app_id()?)
        .append_pair("report_new", "1")
        .append_pair("id", gallery.as_str())
        .append_pair("no", &post.to_string());
    if let Some(confirm) = cx.confirm_id() {
        target.query_pairs_mut().append_pair("confirm_id", confirm);
    }
    let mut gateway = cx.endpoints.mobile("api/redirect.php");
    gateway
        .query_pairs_mut()
        .append_pair("hash", &STANDARD.encode(target.as_str()));
    Ok(gateway)
}

#[derive(Clone, Debug)]
pub struct DeletePost {
    pub gallery: GalleryId,
    pub post: PostId,
}

impl Endpoint for DeletePost {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "no", self.post);
        field(&mut fields, "mode", "board_del");
        super::writer(cx, &mut fields, None, "write_pw", false)?;
        super::token(cx, &mut fields);
        super::form(cx, "api/gall_del.php", fields)
    }
}

#[derive(Clone, Debug)]
pub struct ReadEditPost {
    pub gallery: GalleryId,
    pub post: PostId,
}

impl Endpoint for ReadEditPost {
    json_output!(EditPostInfo);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "no", self.post);
        super::writer(cx, &mut fields, None, "password", false)?;
        super::form(cx, "api/gall_modify.php", fields)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum VoteDirection {
    Up,
    Down,
}

#[derive(Clone, Debug)]
pub struct VotePost {
    pub gallery: GalleryId,
    pub post: PostId,
    pub direction: VoteDirection,
    pub random_code: Option<SecretString>,
    pub captcha: Option<SecretString>,
}

impl Endpoint for VotePost {
    json_output!(VoteResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "no", self.post);
        optional(&mut fields, "confirm_id", cx.confirm_id());
        optional(
            &mut fields,
            "rand_code",
            self.random_code.as_ref().map(SecretString::expose),
        );
        optional(
            &mut fields,
            "captcha_code",
            self.captcha.as_ref().map(SecretString::expose),
        );
        super::form(
            cx,
            match self.direction {
                VoteDirection::Up => "api/_recommend_up.php",
                VoteDirection::Down => "api/_recommend_down.php",
            },
            fields,
        )
    }
}
