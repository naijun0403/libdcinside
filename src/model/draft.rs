use super::{
    AiImage, AiPollReference, ExistingMovie, HeadText, MediaFile, PollReference, RegisteredMovie,
};
use crate::{GalleryId, PostId, SecretString};

#[derive(Clone, Debug)]
pub enum ContentBlock {
    Text(String),
    /// Sent without escaping.
    Html(String),
    Image(MediaFile),
    ExistingImage(u64),
    Movie(RegisteredMovie),
    ExistingMovie(ExistingMovie),
    Poll(PollReference),
    AiPoll(AiPollReference),
    AiImage(AiImage),
    AutoImage(u64),
    Dccon {
        html: String,
        detail_id: u64,
    },
    DcconPair {
        html: String,
        detail_ids: [u64; 2],
    },
}

#[derive(Clone, Debug)]
pub enum PostPrivacy {
    Public,
    /// `None` keeps the existing password on edits and is invalid for new posts.
    Secret(Option<SecretString>),
}

#[derive(Clone, Debug, Default)]
pub struct PostSettings {
    pub fixed: Option<bool>,
    pub privacy: Option<PostPrivacy>,
    pub quick: bool,
    pub use_gallery_nickname: bool,
    pub disallow_repost: bool,
    pub exclude_from_realtime_best: bool,
}

#[derive(Clone, Debug)]
pub struct PostEditState {
    pub(crate) gallery: GalleryId,
    pub(crate) post: PostId,
    pub(crate) image_slots: u64,
    pub(crate) image_hashes: std::collections::BTreeMap<u64, String>,
    pub deleted_images: Vec<u64>,
}

impl PostEditState {
    pub(crate) fn new(gallery: GalleryId, post: PostId, image_slots: u64) -> Self {
        Self {
            gallery,
            post,
            image_slots,
            image_hashes: Default::default(),
            deleted_images: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PostDraft {
    pub subject: String,
    pub content: Vec<ContentBlock>,
    pub head: Option<HeadText>,
    pub captcha: Option<SecretString>,
    pub settings: PostSettings,
    pub edit_state: Option<PostEditState>,
}

impl PostDraft {
    pub fn new(subject: impl Into<String>) -> Self {
        Self {
            subject: subject.into(),
            content: Vec::new(),
            head: None,
            captcha: None,
            settings: PostSettings::default(),
            edit_state: None,
        }
    }

    pub fn text(subject: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            content: vec![ContentBlock::Text(text.into())],
            ..Self::new(subject)
        }
    }
}

pub fn decode_html_entities(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('&') {
        output.push_str(&rest[..start]);
        rest = &rest[start..];
        let decoded = rest
            .as_bytes()
            .iter()
            .take(13)
            .position(|byte| *byte == b';')
            .and_then(|end| {
                let entity = &rest[1..end];
                let character = match entity {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" | "#39" => Some('\''),
                    "nbsp" => Some('\u{a0}'),
                    _ => entity
                        .strip_prefix("#x")
                        .or_else(|| entity.strip_prefix("#X"))
                        .and_then(|v| u32::from_str_radix(v, 16).ok())
                        .or_else(|| entity.strip_prefix('#').and_then(|v| v.parse().ok()))
                        .and_then(char::from_u32),
                }?;
                Some((end, character))
            });
        if let Some((end, character)) = decoded {
            output.push(character);
            rest = &rest[end + 1..];
        } else {
            output.push('&');
            rest = &rest[1..];
        }
    }
    output.push_str(rest);
    output
}

pub fn text_to_html(value: &str) -> String {
    let escaped = value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "<br>");
    format!("<div>{escaped}</div>")
}
