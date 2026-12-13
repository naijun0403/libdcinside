pub use crate::model::{
    AdjacentPost, ContentBlock, Post, PostBody, PostInfo, PostList, PostPrivacy, PostSummary,
    PostWriteResult, RepostInfo, VoteResult,
};
pub use crate::protocol::{PostReadOptions, SearchField};
use crate::{
    Error, GalleryClient, GalleryId, Page, Pages, PostId, Result, SecretString,
    client::{Connection, HandleScope},
    dccon::DcconTag,
    model::{AiPollReference, HeadText, MediaFile, MutationResult, PostDraft, PostEditState},
    poll::{Poll, PollAttachment},
    protocol::{self, ListFilter, ListPosts, PostSearch, VoteDirection},
};
use std::collections::BTreeSet;

impl GalleryClient {
    pub fn posts(&self) -> PostQuery {
        PostQuery {
            client: self.client.clone(),
            request: ListPosts {
                gallery: self.gallery.clone(),
                options: Default::default(),
            },
        }
    }

    pub async fn post(&self, id: PostId) -> Result<PostHandle> {
        self.post_with(id, PostReadOptions::default()).await
    }

    pub async fn post_with(&self, id: PostId, options: PostReadOptions) -> Result<PostHandle> {
        let data = self
            .client
            .run(&protocol::ReadPost {
                gallery: self.gallery.clone(),
                post: id,
                options,
            })
            .await?;
        Ok(PostHandle {
            client: self.client.clone(),
            gallery: self.gallery.clone(),
            data,
        })
    }

    pub fn create_post(&self, subject: impl Into<String>) -> NewPost {
        NewPost {
            gallery: self.clone(),
            draft: PostDraft::new(subject),
            polls: Vec::new(),
        }
    }

    pub async fn edit_draft(&self, id: PostId) -> Result<EditPost> {
        let info = self
            .client
            .run(&protocol::ReadEditPost {
                gallery: self.gallery.clone(),
                post: id,
            })
            .await?;
        if info.id != id || info.gallery != self.gallery {
            return Err(Error::Protocol("edit response belongs to a different post"));
        }
        let mut edit = EditPost::try_from(info.into_draft()?)?;
        edit.origin = Some(self.client.scope.clone());
        Ok(edit)
    }

    /// Saving deletes attachments whose last image reference was removed.
    pub async fn save_post(&self, post: EditPost) -> Result<PostWriteResult> {
        self.client
            .run(&protocol::WritePost {
                gallery: self.gallery.clone(),
                edit: Some(post.id()),
                draft: post.into_draft()?,
            })
            .await
    }
}

#[derive(Clone)]
pub struct PostHandle {
    pub(crate) client: Connection,
    pub(crate) gallery: GalleryId,
    data: Post,
}

impl std::fmt::Debug for PostHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PostHandle")
            .field("gallery", self.gallery_id())
            .field("id", &self.id())
            .finish_non_exhaustive()
    }
}

impl std::ops::Deref for PostHandle {
    type Target = Post;
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl PostHandle {
    pub fn id(&self) -> PostId {
        self.info.id
    }

    pub fn gallery_id(&self) -> &GalleryId {
        &self.gallery
    }

    pub fn into_inner(self) -> Post {
        self.data
    }
}

impl PostHandle {
    pub fn report_link(&self) -> Result<crate::Url> {
        protocol::post_report_link(self.client.context()?, &self.gallery, self.id())
    }

    pub async fn delete(&self) -> Result<MutationResult> {
        self.client
            .run(&protocol::DeletePost {
                gallery: self.gallery.clone(),
                post: self.id(),
            })
            .await
    }

    pub async fn recommend_hit(&self) -> Result<MutationResult> {
        self.client
            .run(&protocol::RecommendHit {
                gallery: self.gallery.clone(),
                post: self.id(),
            })
            .await
    }

    pub async fn upvote(&self) -> Result<VoteResult> {
        self.vote(VoteDirection::Up).await
    }

    pub async fn downvote(&self) -> Result<VoteResult> {
        self.vote(VoteDirection::Down).await
    }

    async fn vote(&self, direction: VoteDirection) -> Result<VoteResult> {
        self.client
            .run(&protocol::VotePost {
                gallery: self.gallery.clone(),
                post: self.id(),
                direction,
                random_code: None,
                captcha: None,
            })
            .await
    }
}

#[must_use = "call send() or pages() to run the query"]
pub struct PostQuery {
    client: Connection,
    pub(crate) request: ListPosts,
}

impl PostQuery {
    pub fn page(mut self, page: Page) -> Self {
        self.request.options.page = page;
        self
    }

    pub fn search(self, keyword: impl Into<String>) -> Self {
        self.search_in(SearchField::default(), keyword)
    }

    pub fn search_in(mut self, field: SearchField, keyword: impl Into<String>) -> Self {
        self.request.options.search = Some(PostSearch {
            field,
            keyword: keyword.into(),
        });
        self
    }

    pub fn recommended(mut self) -> Self {
        self.request.options.filter = ListFilter::Recommended;
        self
    }

    pub fn notices(mut self) -> Self {
        self.request.options.filter = ListFilter::Notice;
        self
    }

    pub fn head(mut self, id: u64) -> Self {
        self.request.options.head_id = Some(id);
        self
    }

    pub fn date(mut self, date: impl Into<String>) -> Self {
        self.request.options.date = Some(date.into());
        self
    }

    pub(crate) async fn fetch(&self) -> Result<PostList> {
        if self
            .request
            .options
            .search
            .as_ref()
            .is_some_and(|s| s.keyword.trim().is_empty())
        {
            return Err(Error::InvalidInput {
                field: "keyword",
                reason: "must not be empty",
            });
        }
        self.client.run(&self.request).await
    }

    pub async fn send(self) -> Result<PostList> {
        self.fetch().await
    }

    pub fn pages(self) -> Pages<Self> {
        Pages::new(self)
    }
}

impl From<DcconTag> for ContentBlock {
    fn from(tag: DcconTag) -> Self {
        Self::Dccon {
            html: tag.html,
            detail_id: tag.detail_id,
        }
    }
}

impl From<(DcconTag, DcconTag)> for ContentBlock {
    fn from((first, second): (DcconTag, DcconTag)) -> Self {
        Self::DcconPair {
            html: first.html + &second.html,
            detail_ids: [first.detail_id, second.detail_id],
        }
    }
}

#[must_use = "call send() to publish this post"]
pub struct NewPost {
    gallery: GalleryClient,
    draft: PostDraft,
    polls: Vec<(usize, Poll)>,
}

impl NewPost {
    pub fn text(self, text: impl Into<String>) -> Self {
        self.block(ContentBlock::Text(text.into()))
    }

    pub fn block(mut self, block: impl Into<ContentBlock>) -> Self {
        self.draft.content.push(block.into());
        self
    }

    pub fn image(self, image: MediaFile) -> Self {
        self.block(ContentBlock::Image(image))
    }

    pub fn poll(mut self, poll: impl Into<PollAttachment>) -> Self {
        match poll.into() {
            PollAttachment::Draft(poll) => self.polls.push((self.draft.content.len(), poll)),
            PollAttachment::Uploaded(reference) => {
                self.draft.content.push(ContentBlock::Poll(reference))
            }
        }
        self
    }

    pub fn ai_poll(self, poll: AiPollReference) -> Self {
        self.block(ContentBlock::AiPoll(poll))
    }

    pub fn head(mut self, head: HeadText) -> Self {
        self.draft.head = Some(head);
        self
    }

    pub fn fixed(mut self, enabled: bool) -> Self {
        self.draft.settings.fixed = Some(enabled);
        self
    }

    pub fn quick(mut self, enabled: bool) -> Self {
        self.draft.settings.quick = enabled;
        self
    }

    pub fn gallery_nickname(mut self, enabled: bool) -> Self {
        self.draft.settings.use_gallery_nickname = enabled;
        self
    }

    pub fn disallow_repost(mut self, enabled: bool) -> Self {
        self.draft.settings.disallow_repost = enabled;
        self
    }

    pub fn exclude_from_realtime_best(mut self, enabled: bool) -> Self {
        self.draft.settings.exclude_from_realtime_best = enabled;
        self
    }

    pub fn public(mut self) -> Self {
        self.draft.settings.privacy = Some(PostPrivacy::Public);
        self
    }

    pub fn secret(mut self, password: impl Into<SecretString>) -> Self {
        self.draft.settings.privacy = Some(PostPrivacy::Secret(Some(password.into())));
        self
    }

    pub fn captcha(mut self, code: impl Into<SecretString>) -> Self {
        self.draft.captcha = Some(code.into());
        self
    }

    pub async fn send(mut self) -> Result<PostWriteResult> {
        if self.polls.len() > 1 {
            return Err(Error::InvalidInput {
                field: "poll",
                reason: "only one poll can be attached to a post",
            });
        }
        let client = &self.gallery.client;
        let mut write = protocol::WritePost {
            gallery: self.gallery.id().clone(),
            draft: self.draft,
            edit: None,
        };
        let Some((index, poll)) = self.polls.pop() else {
            return client.run(&write).await;
        };
        write.validate_with_poll(client.context()?)?;
        let poll = self.gallery.create_poll(poll).await?;
        write
            .draft
            .content
            .insert(index, ContentBlock::Poll(poll.clone()));
        client
            .run(&write)
            .await
            .map_err(|source| Error::PostAfterPoll {
                poll: Box::new(poll),
                source: Box::new(source),
            })
    }
}

#[derive(Clone, Debug)]
#[must_use]
pub struct EditPost {
    origin: Option<HandleScope>,
    state: PostEditState,
    original_images: BTreeSet<u64>,
    draft: PostDraft,
}

fn image_slots(draft: &PostDraft) -> BTreeSet<u64> {
    draft
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ExistingImage(slot) => Some(*slot),
            _ => None,
        })
        .collect()
}

impl TryFrom<PostDraft> for EditPost {
    type Error = Error;
    fn try_from(mut draft: PostDraft) -> Result<Self> {
        let state = draft.edit_state.take().ok_or(Error::InvalidInput {
            field: "edit draft",
            reason: "load an existing post before editing",
        })?;
        Ok(Self {
            state,
            origin: None,
            original_images: image_slots(&draft),
            draft,
        })
    }
}

impl EditPost {
    fn into_draft(mut self) -> Result<PostDraft> {
        if let Some(origin) = &self.origin {
            origin.check()?;
        }
        let kept = image_slots(&self.draft);
        if !kept.is_subset(&self.original_images) {
            return Err(Error::InvalidInput {
                field: "image slot",
                reason: "image was not in this post",
            });
        }
        self.state
            .deleted_images
            .extend(self.original_images.difference(&kept).copied());
        self.draft.edit_state = Some(self.state);
        Ok(self.draft)
    }

    pub fn id(&self) -> PostId {
        self.state.post
    }

    pub fn subject(&self) -> &str {
        &self.draft.subject
    }

    pub fn set_subject(&mut self, subject: impl Into<String>) {
        self.draft.subject = subject.into();
    }

    pub fn set_head(&mut self, head: Option<HeadText>) {
        self.draft.head = head;
    }

    pub fn set_fixed(&mut self, fixed: bool) {
        self.draft.settings.fixed = Some(fixed);
    }

    pub fn set_privacy(&mut self, privacy: PostPrivacy) {
        self.draft.settings.privacy = Some(privacy);
    }

    pub fn set_captcha(&mut self, code: impl Into<SecretString>) {
        self.draft.captcha = Some(code.into());
    }

    pub fn blocks(&self) -> &[ContentBlock] {
        &self.draft.content
    }

    pub fn push(&mut self, block: impl Into<ContentBlock>) {
        self.draft.content.push(block.into());
    }

    pub fn insert(&mut self, index: usize, block: impl Into<ContentBlock>) -> Result<()> {
        if index > self.draft.content.len() {
            return Err(invalid_index());
        }
        self.draft.content.insert(index, block.into());
        Ok(())
    }

    pub fn replace(
        &mut self,
        index: usize,
        block: impl Into<ContentBlock>,
    ) -> Result<ContentBlock> {
        let old = self
            .draft
            .content
            .get_mut(index)
            .ok_or_else(invalid_index)?;
        Ok(std::mem::replace(old, block.into()))
    }

    pub fn remove(&mut self, index: usize) -> Result<ContentBlock> {
        if index >= self.draft.content.len() {
            return Err(invalid_index());
        }
        Ok(self.draft.content.remove(index))
    }

    /// Removes every use of the slot and schedules its file for deletion.
    pub fn remove_image(&mut self, slot: u64) -> Result<()> {
        let before = self.draft.content.len();
        self.draft
            .content
            .retain(|block| !matches!(block, ContentBlock::ExistingImage(id) if *id == slot));
        if self.draft.content.len() == before {
            return Err(Error::InvalidInput {
                field: "image slot",
                reason: "image is not in this post",
            });
        }
        Ok(())
    }
}

fn invalid_index() -> Error {
    Error::InvalidInput {
        field: "block index",
        reason: "out of bounds",
    }
}
