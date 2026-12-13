use super::{Endpoint, Fields, field, json_output, optional};
use crate::{
    CommentId, Context, GalleryId, Page, PostId, Result, SecretString,
    http::Request,
    model::{
        CommentContext, CommentEditInfo, CommentPage, CommentWriteResult, MutationResult,
        TextConStyle,
    },
};

#[derive(Clone, Copy, Debug, Default)]
pub enum CommentSort {
    #[default]
    Default,
    Newest,
    Replies,
}

#[derive(Clone, Debug, Default)]
pub struct CommentOptions {
    pub page: Option<Page>,
    pub sort: CommentSort,
    pub new_style: bool,
    pub permission_password: Option<SecretString>,
    pub focus: Option<CommentId>,
}

#[derive(Clone, Debug)]
pub struct ReadComments {
    pub gallery: GalleryId,
    pub post: PostId,
    pub options: CommentOptions,
}

impl Endpoint for ReadComments {
    json_output!(CommentPage);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "no", self.post);
        optional(&mut fields, "re_page", self.options.page);
        optional(&mut fields, "user_id", cx.confirm_id());
        if self.options.new_style {
            field(&mut fields, "style", "new");
        } else {
            match self.options.sort {
                CommentSort::Default => {}
                CommentSort::Newest => field(&mut fields, "csort", "new"),
                CommentSort::Replies => field(&mut fields, "csort", "reply"),
            }
        }
        optional(
            &mut fields,
            "permission_pw",
            self.options
                .permission_password
                .as_ref()
                .map(SecretString::expose),
        );
        optional(&mut fields, "comment_no", self.options.focus);
        super::read(cx, "api/comment_new.php", fields)
    }
}

fn context(fields: &mut Fields, context: &CommentContext) {
    field(fields, "board_id", &context.board_id);
    optional(fields, "best_chk", context.best_check.as_deref());
    optional(fields, "best_comid", context.best_comment_id.as_deref());
    field(fields, "best_comno", context.best_comment_no);
}

#[derive(Clone, Debug)]
pub struct ReplyTo {
    pub comment: CommentId,
    pub author_id: String,
}

#[derive(Clone, Debug)]
pub enum CommentContent {
    Text(String),
    Dccon {
        html: String,
        detail_id: u64,
    },
    BigDccon {
        html: String,
        detail_id: u64,
    },
    DcconPair {
        html: [String; 2],
        detail_ids: [u64; 2],
        big: bool,
    },
    TextCon {
        first: TextCon,
        second: Option<TextConPartner>,
    },
}

#[derive(Clone, Debug)]
pub struct TextCon {
    pub text: String,
    pub style: TextConStyle,
}

#[derive(Clone, Debug)]
pub enum TextConPartner {
    Text(TextCon),
    Dccon {
        html: String,
        detail_id: u64,
        left: bool,
    },
}

fn validate_dccon(html: &str, detail_id: u64) -> Result<()> {
    if html.trim().is_empty() || detail_id == 0 {
        return Err(crate::Error::InvalidInput {
            field: "dccon",
            reason: "image tag and detail id are required",
        });
    }
    Ok(())
}

impl TextCon {
    fn append(&self, fields: &mut Fields, second: bool) -> Result<()> {
        if self.text.trim().is_empty()
            || self.style.background.trim().is_empty()
            || self.style.foreground.trim().is_empty()
        {
            return Err(crate::Error::InvalidInput {
                field: "text con",
                reason: "text and both colors are required",
            });
        }
        let (memo, bg, fg) = if second {
            ("txtcon2_memo", "txtcon2_bcolor", "txtcon2_fcolor")
        } else {
            ("comment_memo", "txtcon_bcolor", "txtcon_fcolor")
        };
        field(fields, memo, &self.text);
        field(fields, bg, &self.style.background);
        field(fields, fg, &self.style.foreground);
        Ok(())
    }
}

impl CommentContent {
    fn append(&self, fields: &mut Fields) -> Result<()> {
        let big = matches!(
            self,
            Self::BigDccon { .. } | Self::DcconPair { big: true, .. }
        );
        field(fields, "use_bigdccon", u8::from(big));
        match self {
            Self::Text(text) => {
                if text.trim().is_empty() {
                    return Err(crate::Error::InvalidInput {
                        field: "comment",
                        reason: "must not be empty",
                    });
                }
                field(fields, "comment_memo", text);
            }
            Self::Dccon { html, detail_id } | Self::BigDccon { html, detail_id } => {
                validate_dccon(html, *detail_id)?;
                field(fields, "comment_memo", html);
                field(fields, "detail_idx", detail_id);
            }
            Self::DcconPair {
                html, detail_ids, ..
            } => {
                for (index, (tag, id)) in html.iter().zip(detail_ids).enumerate() {
                    validate_dccon(tag, *id)?;
                    field(fields, &format!("detail_idx[{index}]"), id);
                }
                field(fields, "comment_memo", html.concat());
            }
            Self::TextCon { first, second } => {
                first.append(fields, false)?;
                match second {
                    Some(TextConPartner::Text(text)) => text.append(fields, true)?,
                    Some(TextConPartner::Dccon {
                        html,
                        detail_id,
                        left,
                    }) => {
                        validate_dccon(html, *detail_id)?;
                        field(fields, "txtcon_dccon", html);
                        field(fields, "txtcon_dccon_idx", detail_id);
                        field(fields, "txtcon_dccon_left", u8::from(*left));
                    }
                    None => {}
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct WriteComment {
    pub gallery: GalleryId,
    pub post: PostId,
    pub context: CommentContext,
    pub content: CommentContent,
    pub reply_to: Option<ReplyTo>,
    pub captcha: Option<SecretString>,
    pub random_code: Option<SecretString>,
}

impl Endpoint for WriteComment {
    json_output!(CommentWriteResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        self.prepare(
            cx,
            if self.reply_to.is_some() {
                "com_reple"
            } else {
                "com_write"
            },
            None,
        )
    }
}

impl WriteComment {
    fn prepare(&self, cx: &Context, mode: &str, edited: Option<CommentId>) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "no", self.post);
        field(&mut fields, "mode", mode);
        optional(&mut fields, "comment_no", edited);
        field(
            &mut fields,
            "use_gall_nickname",
            u8::from(self.context.use_gallery_nickname),
        );
        context(&mut fields, &self.context);
        if let Some(reply) = &self.reply_to {
            field(&mut fields, "comment_no", reply.comment);
            field(&mut fields, "reple_id", &reply.author_id);
        }
        self.content.append(&mut fields)?;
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
        super::writer(cx, &mut fields, Some("comment_nick"), "comment_pw", false)?;
        super::token(cx, &mut fields);
        super::form(cx, "api/comment_ok.php", fields)
    }
}

#[derive(Clone, Debug)]
pub struct DeleteComment {
    pub gallery: GalleryId,
    pub post: PostId,
    pub comment: CommentId,
    pub context: CommentContext,
}

impl Endpoint for DeleteComment {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "no", self.post);
        field(&mut fields, "comment_no", self.comment);
        field(&mut fields, "mode", "comment_del");
        context(&mut fields, &self.context);
        super::writer(cx, &mut fields, None, "comment_pw", false)?;
        super::token(cx, &mut fields);
        super::form(cx, "api/comment_del.php", fields)
    }
}

#[derive(Clone, Debug)]
pub struct ReadEditComment {
    pub gallery: GalleryId,
    pub post: PostId,
    pub comment: CommentId,
}

impl Endpoint for ReadEditComment {
    json_output!(CommentEditInfo);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        super::member(cx, &mut fields)?;
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "no", self.post);
        field(&mut fields, "comment_no", self.comment);
        super::form(cx, "api/comment_modify", fields)
    }
}

#[derive(Clone, Debug)]
pub struct EditComment {
    pub gallery: GalleryId,
    pub post: PostId,
    pub comment: CommentId,
    pub context: CommentContext,
    pub content: CommentContent,
    pub captcha: Option<SecretString>,
    pub random_code: Option<SecretString>,
}

impl Endpoint for EditComment {
    json_output!(CommentWriteResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        WriteComment {
            gallery: self.gallery.clone(),
            post: self.post,
            context: self.context.clone(),
            content: self.content.clone(),
            reply_to: None,
            captcha: self.captcha.clone(),
            random_code: self.random_code.clone(),
        }
        .prepare(cx, "com_modify", Some(self.comment))
    }
}
