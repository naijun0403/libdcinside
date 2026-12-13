pub use crate::model::{
    Comment, CommentCon, CommentEditInfo, CommentMention, CommentWriteResult, TextConStyle,
};
pub use crate::protocol::{CommentSort, TextCon};
use crate::{
    CommentId, GalleryId, Page, Pages, PostId, Result, SecretString,
    client::Connection,
    dccon::DcconTag,
    model::{CommentContext, MutationResult},
    post::PostHandle,
    protocol::{
        CommentContent, DeleteComment, EditComment, ReadComments, ReadEditComment, ReplyTo,
        TextConPartner, WriteComment,
    },
};

use std::sync::Arc;

#[derive(Clone)]
pub struct Comments {
    pub total_comment: u64,
    pub total_page: u64,
    pub page: u64,
    items: Vec<CommentHandle>,
}

impl std::fmt::Debug for Comments {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Comments")
            .field("page", &self.page)
            .field("total_page", &self.total_page)
            .field("total_comment", &self.total_comment)
            .field("items", &self.items)
            .finish()
    }
}

impl std::ops::Deref for Comments {
    type Target = [CommentHandle];
    fn deref(&self) -> &Self::Target {
        &self.items
    }
}

impl IntoIterator for Comments {
    type Item = CommentHandle;
    type IntoIter = std::vec::IntoIter<Self::Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl<'b> IntoIterator for &'b Comments {
    type Item = &'b CommentHandle;
    type IntoIter = std::slice::Iter<'b, CommentHandle>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

#[derive(Clone)]
pub struct CommentHandle {
    post: Arc<CommentTarget>,
    data: Comment,
}

impl std::fmt::Debug for CommentHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommentHandle")
            .field("gallery", self.gallery_id())
            .field("post", &self.post_id())
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl std::ops::Deref for CommentHandle {
    type Target = Comment;
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl CommentHandle {
    pub fn gallery_id(&self) -> &GalleryId {
        &self.post.gallery
    }

    pub fn post_id(&self) -> PostId {
        self.post.id
    }

    pub fn into_inner(self) -> Comment {
        self.data
    }
}

#[must_use = "call send() or pages() to run the query"]
pub struct CommentQuery {
    post: Arc<CommentTarget>,
    pub(crate) request: ReadComments,
}

impl CommentQuery {
    pub fn page(mut self, page: Page) -> Self {
        self.request.options.page = Some(page);
        self
    }

    pub fn sort(mut self, sort: CommentSort) -> Self {
        self.request.options.new_style = false;
        self.request.options.sort = sort;
        self
    }

    pub fn newest(self) -> Self {
        self.sort(CommentSort::Newest)
    }

    pub fn new_style(mut self) -> Self {
        self.request.options.sort = CommentSort::Default;
        self.request.options.new_style = true;
        self
    }

    pub fn focus(mut self, comment: impl Into<CommentId>) -> Self {
        self.request.options.focus = Some(comment.into());
        self
    }

    pub fn password(mut self, password: impl Into<SecretString>) -> Self {
        self.request.options.permission_password = Some(password.into());
        self
    }

    pub(crate) async fn fetch(&self) -> Result<Comments> {
        let page = self.post.client.run(&self.request).await?;
        Ok(Comments {
            total_comment: page.total_comment,
            total_page: page.total_page,
            page: page.page,
            items: page
                .comments
                .into_iter()
                .map(|data| CommentHandle {
                    post: Arc::clone(&self.post),
                    data,
                })
                .collect(),
        })
    }

    pub async fn send(self) -> Result<Comments> {
        self.fetch().await
    }

    pub fn pages(self) -> Pages<Self> {
        Pages::new(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color([u8; 3]);

impl Color {
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const BLACK: Self = Self::rgb(0, 0, 0);

    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self([red, green, blue])
    }
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [r, g, b] = self.0;
        write!(f, "#{r:02X}{g:02X}{b:02X}")
    }
}

impl TextCon {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: TextConStyle {
                background: Color::WHITE.to_string(),
                foreground: Color::BLACK.to_string(),
            },
        }
    }

    #[must_use]
    pub fn background(mut self, color: Color) -> Self {
        self.style.background = color.to_string();
        self
    }

    #[must_use]
    pub fn foreground(mut self, color: Color) -> Self {
        self.style.foreground = color.to_string();
        self
    }
}

impl From<TextCon> for NewComment {
    fn from(first: TextCon) -> Self {
        CommentContent::TextCon {
            first,
            second: None,
        }
        .into()
    }
}

impl From<(TextCon, TextCon)> for NewComment {
    fn from((first, second): (TextCon, TextCon)) -> Self {
        CommentContent::TextCon {
            first,
            second: Some(TextConPartner::Text(second)),
        }
        .into()
    }
}

impl From<DcconTag> for NewComment {
    fn from(tag: DcconTag) -> Self {
        CommentContent::Dccon {
            html: tag.html,
            detail_id: tag.detail_id,
        }
        .into()
    }
}

impl From<(DcconTag, DcconTag)> for NewComment {
    fn from((first, second): (DcconTag, DcconTag)) -> Self {
        Self::dccon_pair(first, second, false)
    }
}

fn mixed(text: TextCon, tag: DcconTag, left: bool) -> NewComment {
    CommentContent::TextCon {
        first: text,
        second: Some(TextConPartner::Dccon {
            html: tag.html,
            detail_id: tag.detail_id,
            left,
        }),
    }
    .into()
}

impl From<(TextCon, DcconTag)> for NewComment {
    fn from((text, tag): (TextCon, DcconTag)) -> Self {
        mixed(text, tag, false)
    }
}

impl From<(DcconTag, TextCon)> for NewComment {
    fn from((tag, text): (DcconTag, TextCon)) -> Self {
        mixed(text, tag, true)
    }
}

#[derive(Clone, Debug)]
#[must_use]
pub struct NewComment {
    content: CommentContent,
    gallery_nickname: Option<bool>,
    captcha: Option<SecretString>,
    random_code: Option<SecretString>,
}

impl NewComment {
    pub fn text(text: impl Into<String>) -> Self {
        CommentContent::Text(text.into()).into()
    }

    pub fn big_dccon(tag: DcconTag) -> Self {
        CommentContent::BigDccon {
            html: tag.html,
            detail_id: tag.detail_id,
        }
        .into()
    }

    pub fn big_dccon_pair(first: DcconTag, second: DcconTag) -> Self {
        Self::dccon_pair(first, second, true)
    }

    fn dccon_pair(first: DcconTag, second: DcconTag, big: bool) -> Self {
        CommentContent::DcconPair {
            html: [first.html, second.html],
            detail_ids: [first.detail_id, second.detail_id],
            big,
        }
        .into()
    }

    pub fn gallery_nickname(mut self, enabled: bool) -> Self {
        self.gallery_nickname = Some(enabled);
        self
    }

    pub fn captcha(mut self, code: impl Into<SecretString>) -> Self {
        self.captcha = Some(code.into());
        self
    }

    pub fn random_code(mut self, code: impl Into<SecretString>) -> Self {
        self.random_code = Some(code.into());
        self
    }
}

impl From<CommentContent> for NewComment {
    fn from(content: CommentContent) -> Self {
        Self {
            content,
            gallery_nickname: None,
            captcha: None,
            random_code: None,
        }
    }
}

impl From<&str> for NewComment {
    fn from(text: &str) -> Self {
        Self::text(text)
    }
}

impl From<String> for NewComment {
    fn from(text: String) -> Self {
        Self::text(text)
    }
}

impl From<&CommentHandle> for CommentId {
    fn from(comment: &CommentHandle) -> Self {
        comment.id
    }
}

impl From<&Comment> for CommentId {
    fn from(comment: &Comment) -> Self {
        comment.id
    }
}

impl From<&Comment> for ReplyTo {
    fn from(comment: &Comment) -> Self {
        Self {
            comment: comment.id,
            author_id: comment.user_id.clone(),
        }
    }
}

struct CommentTarget {
    client: Connection,
    gallery: GalleryId,
    id: PostId,
    context: CommentContext,
}

impl PostHandle {
    fn comment_target(&self) -> CommentTarget {
        CommentTarget {
            client: self.client.clone(),
            gallery: self.gallery.clone(),
            id: self.id(),
            context: CommentContext::from(&self.info),
        }
    }

    pub fn comments(&self) -> CommentQuery {
        CommentQuery {
            post: Arc::new(self.comment_target()),
            request: ReadComments {
                gallery: self.gallery.clone(),
                post: self.id(),
                options: Default::default(),
            },
        }
    }

    pub async fn comment(&self, content: impl Into<NewComment>) -> Result<CommentWriteResult> {
        self.comment_target()
            .write_comment(content.into(), None)
            .await
    }
}

impl CommentTarget {
    fn comment_context(&self, draft: &NewComment) -> CommentContext {
        let mut context = self.context.clone();
        if let Some(enabled) = draft.gallery_nickname {
            context.use_gallery_nickname = enabled;
        }
        context
    }

    async fn write_comment(
        &self,
        draft: NewComment,
        reply_to: Option<ReplyTo>,
    ) -> Result<CommentWriteResult> {
        self.client
            .run(&WriteComment {
                gallery: self.gallery.clone(),
                post: self.id,
                context: self.comment_context(&draft),
                content: draft.content,
                reply_to,
                captcha: draft.captcha,
                random_code: draft.random_code,
            })
            .await
    }
}

impl CommentHandle {
    pub async fn reply(&self, content: impl Into<NewComment>) -> Result<CommentWriteResult> {
        self.post
            .write_comment(content.into(), Some(ReplyTo::from(&self.data)))
            .await
    }

    pub async fn edit_info(&self) -> Result<CommentEditInfo> {
        self.post
            .client
            .run(&ReadEditComment {
                gallery: self.post.gallery.clone(),
                post: self.post.id,
                comment: self.id,
            })
            .await
    }

    pub async fn edit(&self, content: impl Into<NewComment>) -> Result<CommentWriteResult> {
        let draft = content.into();
        self.post
            .client
            .run(&EditComment {
                gallery: self.post.gallery.clone(),
                post: self.post.id,
                comment: self.id,
                context: self.post.comment_context(&draft),
                content: draft.content,
                captcha: draft.captcha,
                random_code: draft.random_code,
            })
            .await
    }

    pub async fn delete(&self) -> Result<MutationResult> {
        self.post
            .client
            .run(&DeleteComment {
                gallery: self.post.gallery.clone(),
                post: self.post.id,
                comment: self.id,
                context: self.post.context.clone(),
            })
            .await
    }
}
