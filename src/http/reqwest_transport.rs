use super::{Body, Method, Request, Response, Transport};
use crate::{Error, Result};
use futures_util::StreamExt;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct ReqwestOptions {
    pub timeout: Duration,
    pub user_agent: String,
}

impl Default for ReqwestOptions {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            user_agent: "dcinside.app".into(),
        }
    }
}

#[derive(Clone)]
pub struct ReqwestTransport {
    client: reqwest::Client,
    options: ReqwestOptions,
}

impl ReqwestTransport {
    pub fn new() -> Result<Self> {
        Self::with_options(ReqwestOptions::default())
    }

    pub fn with_options(options: ReqwestOptions) -> Result<Self> {
        let builder = reqwest::Client::builder();
        #[cfg(not(target_arch = "wasm32"))]
        let builder = builder
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never());
        let client = builder.build().map_err(map_error)?;
        Ok(Self::from_client(client, options))
    }

    /// Disable automatic redirects and retries on the supplied client.
    pub fn from_client(client: reqwest::Client, options: ReqwestOptions) -> Self {
        Self { client, options }
    }
}

fn map_error(error: reqwest::Error) -> Error {
    if error.is_timeout() {
        Error::Timeout
    } else {
        Error::Transport(error.without_url().to_string())
    }
}

impl ReqwestTransport {
    fn prepare(&self, request: Request) -> Result<reqwest::RequestBuilder> {
        let method = match request.method {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
        };
        let mut builder = self
            .client
            .request(method, request.url)
            .timeout(self.options.timeout);
        #[cfg(not(target_arch = "wasm32"))]
        {
            if !request
                .headers
                .iter()
                .any(|(key, _)| key.eq_ignore_ascii_case("user-agent"))
            {
                builder = builder.header("User-Agent", &self.options.user_agent);
            }
        }
        for (key, value) in request.headers {
            #[cfg(target_arch = "wasm32")]
            if key.eq_ignore_ascii_case("referer") || key.eq_ignore_ascii_case("user-agent") {
                continue;
            }
            builder = builder.header(key, value);
        }
        match request.body {
            Body::Empty => {}
            Body::Form { fields } => {
                let encoded = url::form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(fields)
                    .finish();
                builder = builder
                    .header("Content-Type", "application/x-www-form-urlencoded")
                    .body(encoded);
            }
            Body::Raw { content_type, data } => {
                builder = builder.header("Content-Type", content_type).body(data);
            }
            Body::Multipart { fields, files } => {
                let mut form = reqwest::multipart::Form::new();
                for (key, value) in fields {
                    form = form.text(key, value);
                }
                for file in files {
                    let part = reqwest::multipart::Part::bytes(file.data.to_vec())
                        .file_name(file.filename)
                        .mime_str(&file.content_type)
                        .map_err(map_error)?;
                    form = form.part(file.field, part);
                }
                builder = builder.multipart(form);
            }
        }
        Ok(builder)
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl Transport for ReqwestTransport {
    async fn send(&self, request: Request) -> Result<Response> {
        let limit = request.response_limit;
        let response = self.prepare(request)?.send().await.map_err(map_error)?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(key, value)| {
                value
                    .to_str()
                    .ok()
                    .map(|value| (key.to_string(), value.to_owned()))
            })
            .collect();
        if response
            .content_length()
            .is_some_and(|size| size > limit as u64)
        {
            return Err(Error::ResponseTooLarge { limit });
        }
        let mut stream = response.bytes_stream();
        let mut body = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(map_error)?;
            if chunk.len() > limit.saturating_sub(body.len()) {
                return Err(Error::ResponseTooLarge { limit });
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Response {
            status,
            headers,
            body: body.into(),
        })
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{
        AppIdentity, Context, MemberSession, PostId, Session,
        model::CommentContext,
        poll::Poll,
        protocol::{CommentContent, CreatePoll, Endpoint, WriteComment},
    };

    fn prepare(endpoint: impl Endpoint) -> reqwest::Request {
        let context = Context {
            identity: Some(AppIdentity::new("app").unwrap()),
            session: Session::Member(MemberSession::new("writer").unwrap()),
            ..Default::default()
        };
        let request = endpoint.request(&context).unwrap();
        ReqwestTransport::new()
            .unwrap()
            .prepare(request)
            .unwrap()
            .build()
            .unwrap()
    }

    #[test]
    fn comment_form_is_encoded_once() {
        let request = prepare(WriteComment {
            gallery: "test".parse().unwrap(),
            post: PostId::new(42).unwrap(),
            context: CommentContext::default(),
            content: CommentContent::Text("한글 & +".into()),
            reply_to: None,
            captcha: None,
            random_code: None,
        });
        assert_eq!(
            request.headers()["content-type"],
            "application/x-www-form-urlencoded"
        );
        let body = request.body().unwrap().as_bytes().unwrap();
        assert!(
            std::str::from_utf8(body)
                .unwrap()
                .split('&')
                .any(|pair| pair == "comment_memo=%ED%95%9C%EA%B8%80+%26+%2B")
        );
    }

    #[test]
    fn even_text_only_polls_use_multipart() {
        let request = prepare(CreatePoll {
            gallery: "test".parse().unwrap(),
            options: Poll::new("test").choices(["yes", "no"]).into(),
        });
        assert!(
            request.headers()["content-type"]
                .to_str()
                .unwrap()
                .starts_with("multipart/form-data; boundary=")
        );
    }
}
