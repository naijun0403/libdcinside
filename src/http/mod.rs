use crate::Result;
use bytes::Bytes;
use std::{fmt, time::Duration};
use url::Url;

#[cfg(feature = "reqwest")]
mod reqwest_transport;
#[cfg(feature = "reqwest")]
pub use reqwest_transport::{ReqwestOptions, ReqwestTransport};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Method {
    Get,
    Post,
}

#[derive(Clone)]
pub struct Attachment {
    pub field: String,
    pub filename: String,
    pub content_type: String,
    pub data: Bytes,
}

impl fmt::Debug for Attachment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Attachment")
            .field("field", &self.field)
            .field("content_type", &self.content_type)
            .field("length", &self.data.len())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Default)]
pub enum Body {
    #[default]
    Empty,
    Form {
        fields: Vec<(String, String)>,
    },
    Raw {
        content_type: String,
        data: Bytes,
    },
    Multipart {
        fields: Vec<(String, String)>,
        files: Vec<Attachment>,
    },
}

impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("Empty"),
            Self::Form { fields } => f
                .debug_struct("Form")
                .field("field_count", &fields.len())
                .finish(),
            Self::Raw { content_type, data } => f
                .debug_struct("Raw")
                .field("content_type", content_type)
                .field("length", &data.len())
                .finish(),
            Self::Multipart { fields, files } => f
                .debug_struct("Multipart")
                .field("field_count", &fields.len())
                .field("file_count", &files.len())
                .finish_non_exhaustive(),
        }
    }
}

#[derive(Clone)]
pub struct Request {
    pub method: Method,
    pub url: Url,
    pub headers: Vec<(String, String)>,
    pub body: Body,
    pub response_limit: usize,
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("body", &self.body)
            .field("response_limit", &self.response_limit)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Bytes,
}

impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Response")
            .field("status", &self.status)
            .field("length", &self.body.len())
            .finish_non_exhaustive()
    }
}

impl Response {
    pub fn json(body: impl Into<Bytes>) -> Self {
        Self {
            status: 200,
            headers: Vec::new(),
            body: body.into(),
        }
    }

    pub fn retry_after(&self) -> Option<Duration> {
        self.headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("retry-after"))?
            .1
            .parse::<u64>()
            .ok()
            .map(Duration::from_secs)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub trait TransportBounds: Send + Sync {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + Sync + ?Sized> TransportBounds for T {}
#[cfg(target_arch = "wasm32")]
pub trait TransportBounds {}
#[cfg(target_arch = "wasm32")]
impl<T: ?Sized> TransportBounds for T {}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait Transport: TransportBounds {
    /// Return every status without following redirects or retrying writes.
    /// Enforce `response_limit` while reading, even without `Content-Length`.
    async fn send(&self, request: Request) -> Result<Response>;
}
