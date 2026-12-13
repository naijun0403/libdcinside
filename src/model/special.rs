use super::{MediaFile, wire};
use crate::{Error, GalleryId, PostId, Result, SecretString};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PollPermission {
    #[default]
    Everyone,
    FixedNickname,
    GalleryMember,
}

impl PollPermission {
    pub fn regular(self) -> &'static str {
        match self {
            Self::Everyone => "A",
            Self::FixedNickname => "M",
            Self::GalleryMember => "G",
        }
    }

    pub fn ai(self) -> &'static str {
        match self {
            Self::Everyone => "all",
            Self::FixedNickname => "fixed",
            Self::GalleryMember => "member",
        }
    }

    pub(crate) fn from_code(value: &str) -> Option<Self> {
        match value {
            "all" | "A" => Some(Self::Everyone),
            "fixed" | "M" => Some(Self::FixedNickname),
            "member" | "G" => Some(Self::GalleryMember),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PollDeadline {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
}

impl PollDeadline {
    pub fn new(year: u16, month: u8, day: u8, hour: u8, minute: u8) -> Result<Self> {
        if !super::valid_local_minute(year, month, day, hour, minute) {
            return Err(Error::InvalidInput {
                field: "poll deadline",
                reason: "invalid local date or time",
            });
        }
        Ok(Self {
            year,
            month,
            day,
            hour,
            minute,
        })
    }

    pub fn regular(self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute
        )
    }

    pub fn ai(self) -> String {
        format!(
            "{:04}{:02}{:02}{:02}{:02}",
            self.year, self.month, self.day, self.hour, self.minute
        )
    }
}

#[derive(Clone, Debug)]
pub struct PollChoice {
    pub text: String,
    pub image: Option<MediaFile>,
}

impl PollChoice {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            image: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PollOptions {
    pub title: String,
    pub choices: Vec<PollChoice>,
    pub max_choices: Option<u32>,
    pub preview_results: bool,
    pub permission: String,
    pub end_date: Option<String>,
}

impl PollOptions {
    #[cfg(feature = "raw")]
    pub fn new(
        title: impl Into<String>,
        choices: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self::with_choices(title, choices.into_iter().map(PollChoice::text).collect())
    }

    pub(crate) fn with_choices(title: impl Into<String>, choices: Vec<PollChoice>) -> Self {
        Self {
            title: title.into(),
            choices,
            max_choices: None,
            preview_results: false,
            permission: PollPermission::Everyone.regular().into(),
            end_date: None,
        }
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if self.title.trim().is_empty()
            || self.choices.len() < 2
            || self
                .choices
                .iter()
                .any(|choice| choice.text.trim().is_empty())
        {
            return Err(Error::InvalidInput {
                field: "poll",
                reason: "a title and at least two nonempty choices are required",
            });
        }
        if self
            .max_choices
            .is_some_and(|count| count < 2 || count as usize > self.choices.len())
        {
            return Err(Error::InvalidInput {
                field: "poll selection count",
                reason: "use None for a single choice or a limit between two and the choice count",
            });
        }
        validate_poll_settings(&self.permission, self.end_date.as_deref())?;
        for image in self
            .choices
            .iter()
            .filter_map(|choice| choice.image.as_ref())
        {
            image.validate()?;
            if !image.content_type.starts_with("image/") {
                return Err(Error::InvalidInput {
                    field: "poll image",
                    reason: "expected an image MIME type",
                });
            }
        }
        Ok(())
    }
}

fn validate_poll_settings(permission: &str, end: Option<&str>) -> Result<()> {
    if permission.trim().is_empty() || end.is_some_and(|value| value.trim().is_empty()) {
        return Err(Error::InvalidInput {
            field: "poll settings",
            reason: "permission and configured end date must not be empty",
        });
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct PollReference {
    pub confirmation: SecretString,
    pub title: String,
    pub end_date: Option<String>,
    pub(crate) gallery: Option<GalleryId>,
    pub(crate) post: Option<PostId>,
}

impl PollReference {
    pub fn new(confirmation: impl Into<SecretString>) -> Result<Self> {
        let confirmation = confirmation.into();
        if confirmation.expose().trim().is_empty() {
            return Err(Error::InvalidInput {
                field: "poll confirmation",
                reason: "must not be empty",
            });
        }
        Ok(Self {
            confirmation,
            title: String::new(),
            end_date: None,
            gallery: None,
            post: None,
        })
    }
    pub(crate) fn validate_for(&self, gallery: &GalleryId) -> Result<()> {
        if self.confirmation.expose().trim().is_empty()
            || self
                .gallery
                .as_ref()
                .is_some_and(|original| original != gallery)
        {
            return Err(Error::InvalidInput {
                field: "poll reference",
                reason: "missing confirmation or mismatched gallery",
            });
        }
        Ok(())
    }
    pub(crate) fn validate_attachment(
        &self,
        gallery: &GalleryId,
        post: Option<PostId>,
    ) -> Result<()> {
        self.validate_for(gallery)?;
        validate_poll_post(self.post, post)
    }
}

#[derive(Clone)]
pub struct AiPollReference {
    pub key: SecretString,
    pub title: String,
    pub end_date: Option<String>,
    pub frame: String,
    pub confirmation: Option<SecretString>,
    pub(crate) gallery: Option<GalleryId>,
    pub(crate) post: Option<PostId>,
}

impl std::fmt::Debug for AiPollReference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiPollReference")
            .field("title", &self.title)
            .field("end_date", &self.end_date)
            .finish_non_exhaustive()
    }
}

impl AiPollReference {
    pub fn new(key: impl Into<SecretString>) -> Result<Self> {
        let key = key.into();
        if key.expose().trim().is_empty() {
            return Err(Error::InvalidInput {
                field: "AI poll key",
                reason: "must not be empty",
            });
        }
        Ok(Self {
            key,
            title: String::new(),
            end_date: None,
            frame: String::new(),
            confirmation: None,
            gallery: None,
            post: None,
        })
    }
    pub(crate) fn validate_for(&self, gallery: &GalleryId) -> Result<()> {
        if self.key.expose().trim().is_empty()
            || self
                .gallery
                .as_ref()
                .is_some_and(|original| original != gallery)
        {
            return Err(Error::InvalidInput {
                field: "AI poll reference",
                reason: "missing key or mismatched gallery",
            });
        }
        Ok(())
    }
    pub(crate) fn validate_attachment(
        &self,
        gallery: &GalleryId,
        post: Option<PostId>,
    ) -> Result<()> {
        self.validate_for(gallery)?;
        validate_poll_post(self.post, post)
    }
}

fn validate_poll_post(original: Option<PostId>, post: Option<PostId>) -> Result<()> {
    if original.is_some() && original != post {
        return Err(Error::InvalidInput {
            field: "poll reference",
            reason: "poll belongs to another post",
        });
    }
    Ok(())
}

#[derive(Clone, Deserialize)]
pub struct AiPollDraft {
    #[serde(deserialize_with = "wire::secret")]
    pub key: SecretString,
    #[serde(default, deserialize_with = "wire::text")]
    pub status: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub frame: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub title: String,
    #[serde(default, deserialize_with = "wire::list")]
    pub options: Vec<String>,
    #[serde(default, rename = "multi", deserialize_with = "wire::boolean")]
    pub multiple: bool,
    #[serde(default, deserialize_with = "wire::text")]
    pub permission: String,
    #[serde(default, deserialize_with = "wire::optional_text")]
    pub ends_at: Option<String>,
    #[serde(skip)]
    pub(crate) gallery: Option<GalleryId>,
    #[serde(skip)]
    pub(crate) post: Option<PostId>,
}

impl std::fmt::Debug for AiPollDraft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiPollDraft")
            .field("status", &self.status)
            .field("title", &self.title)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl AiPollDraft {
    pub fn attachment(&self) -> Result<AiPollReference> {
        let mut reference = AiPollReference::new(self.key.clone())?;
        reference.title = self.title.clone();
        reference.end_date = self.ends_at.clone();
        reference.gallery = self.gallery.clone();
        reference.post = self.post;
        reference.frame = self.frame.clone();
        Ok(reference)
    }
}

#[derive(Clone, Debug, Default)]
pub struct AiPollChanges {
    pub title: Option<String>,
    pub options: Option<Vec<String>>,
    pub multiple: Option<bool>,
    pub permission: Option<String>,
    /// `None` leaves the date unchanged. `Some("")` selects the one-day option.
    pub end_date: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AiPollRequest {
    pub subject: String,
    pub text: String,
    pub post: Option<PostId>,
    pub source: Option<(GalleryId, PostId)>,
    pub multiple: bool,
    pub permission: String,
    pub end_date: Option<String>,
}

impl AiPollRequest {
    pub fn new(subject: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            subject: subject.into(),
            text: text.into(),
            post: None,
            source: None,
            multiple: false,
            permission: PollPermission::Everyone.ai().into(),
            end_date: None,
        }
    }
    pub(crate) fn validate(&self) -> Result<()> {
        validate_poll_settings(
            &self.permission,
            self.end_date.as_deref().filter(|date| !date.is_empty()),
        )?;
        if self.subject.trim().is_empty() && self.text.trim().is_empty() && self.source.is_none() {
            return Err(Error::InvalidInput {
                field: "AI poll",
                reason: "provide a subject, content, or source post",
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct ExistingMovie {
    pub id: u64,
    pub thumbnail: String,
    pub description: String,
    pub tags: Vec<String>,
    pub allow_download: bool,
    pub(crate) token: SecretString,
    pub(crate) gallery: GalleryId,
    pub(crate) post: PostId,
}

impl ExistingMovie {
    pub(crate) fn form_value(&self) -> Result<String> {
        if self.id == 0 || self.token.expose().is_empty() || self.token.expose().contains('|') {
            return Err(Error::InvalidInput {
                field: "existing movie",
                reason: "invalid movie identifier or token",
            });
        }
        Ok(format!("{}|{}", self.id, self.token.expose()))
    }
}

#[derive(Clone, Debug)]
pub struct AiImage {
    pub image: String,
    pub hide_prompt: bool,
    pub content_image: Option<String>,
}

impl AiImage {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.image.trim().is_empty() {
            return Err(Error::InvalidInput {
                field: "AI image",
                reason: "an image reference is required",
            });
        }
        Ok(())
    }
}
