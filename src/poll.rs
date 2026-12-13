pub use crate::model::{
    AiPollDraft, AiPollReference, PollChoice, PollDeadline, PollEvent, PollFinishPrompt, PollFrame,
    PollKind, PollPermission, PollReference,
};
use crate::{
    Error, GalleryClient, GalleryId, PostId, Result,
    model::{AiPollChanges, AiPollRequest, MediaFile, MutationResult, PollOptions},
    protocol::{SaveAiPoll, UpdatePollEnd},
};

#[derive(Clone, Debug)]
pub enum PollAttachment {
    Draft(Poll),
    Uploaded(PollReference),
}

impl From<Poll> for PollAttachment {
    fn from(poll: Poll) -> Self {
        Self::Draft(poll)
    }
}

impl From<PollReference> for PollAttachment {
    fn from(poll: PollReference) -> Self {
        Self::Uploaded(poll)
    }
}

impl From<&PollReference> for PollAttachment {
    fn from(poll: &PollReference) -> Self {
        Self::Uploaded(poll.clone())
    }
}

#[derive(Clone, Debug)]
#[must_use]
pub struct Poll(PollOptions);

impl Poll {
    pub fn new(title: impl Into<String>) -> Self {
        Self(PollOptions::with_choices(title, Vec::new()))
    }

    pub fn choice(mut self, choice: impl Into<PollChoice>) -> Self {
        self.0.choices.push(choice.into());
        self
    }

    pub fn choices(mut self, choices: impl IntoIterator<Item = impl Into<PollChoice>>) -> Self {
        self.0.choices.extend(choices.into_iter().map(Into::into));
        self
    }

    pub fn permission(mut self, permission: PollPermission) -> Self {
        self.0.permission = permission.regular().into();
        self
    }

    pub fn multiple(mut self, limit: u32) -> Self {
        self.0.max_choices = Some(limit);
        self
    }

    pub fn preview_results(mut self, enabled: bool) -> Self {
        self.0.preview_results = enabled;
        self
    }

    pub fn deadline(mut self, deadline: PollDeadline) -> Self {
        self.0.end_date = Some(deadline.regular());
        self
    }
}

impl From<Poll> for PollOptions {
    fn from(poll: Poll) -> Self {
        poll.0
    }
}

impl PollChoice {
    pub fn with_image(mut self, file: MediaFile) -> Self {
        self.image = Some(file);
        self
    }
}

impl From<&str> for PollChoice {
    fn from(text: &str) -> Self {
        Self::text(text)
    }
}

impl From<String> for PollChoice {
    fn from(text: String) -> Self {
        Self::text(text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AiDeadline {
    OneDay,
    Maximum,
    At(PollDeadline),
}

impl From<PollDeadline> for AiDeadline {
    fn from(deadline: PollDeadline) -> Self {
        Self::At(deadline)
    }
}

impl AiDeadline {
    fn encode(self) -> String {
        match self {
            Self::OneDay => String::new(),
            Self::Maximum => "max".into(),
            Self::At(deadline) => deadline.ai(),
        }
    }
}

#[derive(Clone, Debug)]
#[must_use]
pub struct AiPoll(AiPollRequest);

impl AiPoll {
    pub fn new(subject: impl Into<String>, text: impl Into<String>) -> Self {
        Self(AiPollRequest::new(subject, text))
    }

    pub fn source(mut self, gallery: GalleryId, post: PostId) -> Self {
        self.0.source = Some((gallery, post));
        self
    }

    pub fn for_post(mut self, post: PostId) -> Self {
        self.0.post = Some(post);
        self
    }

    pub fn multiple(mut self, enabled: bool) -> Self {
        self.0.multiple = enabled;
        self
    }

    pub fn permission(mut self, permission: PollPermission) -> Self {
        self.0.permission = permission.ai().into();
        self
    }

    pub fn deadline(mut self, deadline: impl Into<AiDeadline>) -> Self {
        self.0.end_date = Some(deadline.into().encode());
        self
    }
}

impl From<AiPoll> for AiPollRequest {
    fn from(poll: AiPoll) -> Self {
        poll.0
    }
}

#[derive(Clone, Debug, Default)]
#[must_use]
pub struct AiPollEdit(AiPollChanges);

impl AiPollEdit {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.0.title = Some(title.into());
        self
    }

    pub fn choices(mut self, choices: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.0.options = Some(choices.into_iter().map(Into::into).collect());
        self
    }

    pub fn multiple(mut self, enabled: bool) -> Self {
        self.0.multiple = Some(enabled);
        self
    }

    pub fn permission(mut self, permission: PollPermission) -> Self {
        self.0.permission = Some(permission.ai().into());
        self
    }

    pub fn deadline(mut self, deadline: impl Into<AiDeadline>) -> Self {
        self.0.end_date = Some(deadline.into().encode());
        self
    }
}

impl GalleryClient {
    pub async fn set_poll_deadline(
        &self,
        post: PostId,
        poll: &PollReference,
        deadline: Option<PollDeadline>,
    ) -> Result<MutationResult> {
        self.client
            .run(&UpdatePollEnd {
                gallery: self.gallery.clone(),
                post,
                poll: poll.clone(),
                end_date: deadline.map(PollDeadline::regular),
            })
            .await
    }

    pub async fn update_ai_poll(
        &self,
        poll: &AiPollReference,
        edit: AiPollEdit,
    ) -> Result<MutationResult> {
        let changes = edit.0;
        if changes.title.is_none()
            && changes.options.is_none()
            && changes.multiple.is_none()
            && changes.permission.is_none()
            && changes.end_date.is_none()
        {
            return Err(Error::InvalidInput {
                field: "AI poll changes",
                reason: "specify at least one change",
            });
        }
        self.client
            .run(&SaveAiPoll {
                gallery: self.gallery.clone(),
                poll: poll.clone(),
                changes,
            })
            .await
    }
}
