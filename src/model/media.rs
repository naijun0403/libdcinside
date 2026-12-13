use super::wire;
use crate::{Error, Result, SecretString};
use bytes::Bytes;
use serde::Deserialize;

#[derive(Clone)]
pub struct MediaFile {
    pub filename: String,
    pub content_type: String,
    pub data: Bytes,
}

impl std::fmt::Debug for MediaFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaFile")
            .field("content_type", &self.content_type)
            .field("length", &self.data.len())
            .finish_non_exhaustive()
    }
}

impl MediaFile {
    pub fn new(
        filename: impl Into<String>,
        content_type: impl Into<String>,
        data: impl Into<Bytes>,
    ) -> Self {
        Self {
            filename: filename.into(),
            content_type: content_type.into(),
            data: data.into(),
        }
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if self.data.is_empty() {
            return Err(Error::InvalidInput {
                field: "media",
                reason: "must not be empty",
            });
        }
        if self.filename.is_empty() || self.filename.contains(['\r', '\n', '/', '\\']) {
            return Err(Error::InvalidInput {
                field: "filename",
                reason: "expected a filename without a directory or line break",
            });
        }
        if !self.content_type.contains('/') || self.content_type.contains(['\r', '\n']) {
            return Err(Error::InvalidInput {
                field: "content type",
                reason: "expected a MIME type",
            });
        }
        Ok(())
    }

    pub(crate) fn part(&self, field: impl Into<String>) -> crate::http::Attachment {
        crate::http::Attachment {
            field: field.into(),
            filename: self.filename.clone(),
            content_type: self.content_type.clone(),
            data: self.data.clone(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MovieOptions {
    pub allow_download: bool,
    pub description: String,
    pub tags: Vec<String>,
    pub thumbnail: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct UploadedMovie {
    #[serde(rename = "file_no", deserialize_with = "wire::number")]
    pub file_id: u64,
    #[serde(default, rename = "thum_url_arr", deserialize_with = "wire::list")]
    pub thumbnails: Vec<String>,
    #[serde(deserialize_with = "wire::number")]
    pub width: u64,
    #[serde(deserialize_with = "wire::number")]
    pub height: u64,
    #[serde(default, rename = "msg", deserialize_with = "wire::optional_text")]
    pub message: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RegisteredMovie {
    pub id: u64,
    pub file_id: u64,
    pub thumbnail: String,
    pub(crate) token: SecretString,
}

impl RegisteredMovie {
    pub(crate) fn form_value(&self) -> String {
        format!("{}|{}|{}", self.id, self.token.expose(), self.file_id)
    }
}
