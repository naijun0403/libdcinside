use std::time::Duration;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("invalid {field}: {reason}")]
    InvalidInput {
        field: &'static str,
        reason: &'static str,
    },
    #[error("the client identity or session changed. Obtain a new handle from the client")]
    StaleHandle,
    #[error("this endpoint requires an app identity")]
    MissingAppIdentity,
    #[error("this endpoint requires a member session")]
    AuthenticationRequired,
    #[error("writing requires a guest identity or member session")]
    WriterRequired,
    /// The poll was uploaded. Check for the post before retrying and reuse the poll.
    #[error("poll uploaded but post submission failed: {source}")]
    PostAfterPoll {
        poll: Box<crate::model::PollReference>,
        #[source]
        source: Box<Error>,
    },
    #[error("HTTP {status}")]
    Http {
        status: u16,
        retry_after: Option<Duration>,
    },
    #[error("DCInside rejected the request: {cause}")]
    Api {
        cause: String,
        message: Option<String>,
        status: Option<String>,
    },
    #[error("unexpected response: {0}")]
    Protocol(&'static str),
    #[error("invalid JSON at line {line}, column {column}")]
    Decode { line: usize, column: usize },
    #[error("response exceeds the {limit} byte limit")]
    ResponseTooLarge { limit: usize },
    #[error("request timed out")]
    Timeout,
    #[error("transport failed: {0}")]
    Transport(String),
}

impl From<serde_json::Error> for Error {
    fn from(value: serde_json::Error) -> Self {
        if value.is_data() && value.line() == 0 && value.column() == 0 {
            return Self::Protocol("response fields do not match the endpoint schema");
        }
        Self::Decode {
            line: value.line(),
            column: value.column(),
        }
    }
}

impl Error {
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::Http { retry_after, .. } => *retry_after,
            Self::PostAfterPoll { source, .. } => source.retry_after(),
            _ => None,
        }
    }
}
