mod account;
mod comments;
mod dccon;
mod discovery;
mod management;
mod media;
mod membership;
mod polls;
mod posts;
mod registration;

pub use account::*;
pub use comments::*;
pub use dccon::*;
pub use discovery::*;
pub use management::*;
pub use media::*;
pub use membership::*;
pub use polls::*;
pub use posts::*;
pub use registration::*;

use crate::{
    Context, Error, ReadRoute, Result, Session,
    http::{Body, Method, Request, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;

pub trait Endpoint {
    type Output;
    fn request(&self, context: &Context) -> Result<Request>;
    fn decode(&self, body: &[u8]) -> Result<Self::Output>;
}

pub const DEFAULT_RESPONSE_LIMIT: usize = 8 * 1024 * 1024;

pub fn decode<T: DeserializeOwned>(body: &[u8]) -> Result<T> {
    serde_json::from_value(single(body)?).map_err(Into::into)
}

pub(crate) fn json(body: &[u8]) -> Result<Value> {
    let body = body.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(body);
    Ok(serde_json::from_slice(body)?)
}

pub(crate) fn single(body: &[u8]) -> Result<Value> {
    let value = single_object(body)?;
    check_failure(&value)?;
    Ok(value)
}

fn single_object(body: &[u8]) -> Result<Value> {
    let value = match json(body)? {
        Value::Array(mut values) if values.len() == 1 => values.remove(0),
        value @ Value::Object(_) => value,
        _ => {
            return Err(Error::Protocol(
                "expected an object or a single-object envelope",
            ));
        }
    };
    if !value.is_object() {
        return Err(Error::Protocol("expected an object"));
    }
    Ok(value)
}

pub(crate) fn check_failure(value: &Value) -> Result<()> {
    if let Some(result) = value.get("result") {
        if !crate::model::wire::boolean(result.clone())
            .map_err(|_| Error::Protocol("invalid result flag"))?
        {
            let scalar = |key: &str| {
                value
                    .get(key)
                    .and_then(|v| crate::model::wire::optional_text(v.clone()).ok().flatten())
            };
            return Err(Error::Api {
                cause: scalar("cause").unwrap_or_else(|| "unspecified failure".into()),
                message: scalar("message"),
                status: scalar("status"),
            });
        }
    }
    Ok(())
}

macro_rules! json_output {
    ($output:ty) => {
        type Output = $output;
        fn decode(&self, body: &[u8]) -> crate::Result<Self::Output> {
            super::decode(body)
        }
    };
}
pub(crate) use json_output;

pub(crate) type Fields = Vec<(String, String)>;
pub(crate) fn field(fields: &mut Fields, key: &str, value: impl ToString) {
    fields.push((key.into(), value.to_string()));
}
pub(crate) fn optional(fields: &mut Fields, key: &str, value: Option<impl ToString>) {
    if let Some(value) = value {
        field(fields, key, value);
    }
}

pub(crate) fn base_request(method: Method, url: url::Url, body: Body) -> Request {
    Request {
        method,
        url,
        body,
        headers: vec![("Referer".into(), "http://www.dcinside.com".into())],
        response_limit: DEFAULT_RESPONSE_LIMIT,
    }
}

pub(crate) fn read(cx: &Context, path: &str, mut fields: Fields) -> Result<Request> {
    field(&mut fields, "app_id", cx.app_id()?);
    let mut url = cx.endpoints.app(path);
    url.query_pairs_mut().extend_pairs(fields);
    if cx.read_route == ReadRoute::Redirect {
        let encoded = STANDARD.encode(url.as_str());
        url = cx.endpoints.app("api/redirect.php");
        url.query_pairs_mut().append_pair("hash", &encoded);
    }
    Ok(base_request(Method::Get, url, Body::Empty))
}

pub(crate) fn read_redirect(request: &Request, response: &Response) -> Result<Option<Url>> {
    if request.method != Method::Get || !request.url.path().ends_with("/api/redirect.php") {
        return Ok(None);
    }
    let invalid = || Error::Protocol("unexpected read redirect");
    let encoded = request
        .url
        .query_pairs()
        .find(|(key, _)| key == "hash")
        .map(|(_, value)| value.into_owned())
        .ok_or_else(invalid)?;
    let decoded = STANDARD.decode(encoded).map_err(|_| invalid())?;
    let target =
        Url::parse(std::str::from_utf8(&decoded).map_err(|_| invalid())?).map_err(|_| invalid())?;
    let location = response
        .headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("location"))
        .map(|(_, value)| value.as_str())
        .ok_or_else(invalid)?;
    let redirected = request.url.join(location).map_err(|_| invalid())?;
    if target.origin() != request.url.origin()
        || redirected.origin() != target.origin()
        || !redirected.username().is_empty()
        || redirected.password().is_some()
        || redirected.path() != target.path()
        || redirected.fragment().is_some()
    {
        return Err(invalid());
    }
    let mut expected: Vec<_> = target
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let mut actual = Vec::new();
    let mut server_hash = None;
    for (key, value) in redirected.query_pairs() {
        if key == "hash" {
            if server_hash.replace(value).is_some() {
                return Err(invalid());
            }
        } else {
            actual.push((key.into_owned(), value.into_owned()));
        }
    }
    if !server_hash.is_some_and(|hash| !hash.is_empty()) {
        return Err(invalid());
    }
    expected.sort_unstable();
    actual.sort_unstable();
    if expected != actual {
        return Err(invalid());
    }
    Ok(Some(redirected))
}

pub(crate) fn form(cx: &Context, path: &str, mut fields: Fields) -> Result<Request> {
    field(&mut fields, "app_id", cx.app_id()?);
    Ok(urlencoded(cx.endpoints.app(path), fields))
}

pub(crate) fn multipart(url: url::Url, fields: Fields) -> Request {
    base_request(
        Method::Post,
        url,
        Body::Multipart {
            fields,
            files: Vec::new(),
        },
    )
}

pub(crate) fn urlencoded(url: Url, fields: Fields) -> Request {
    base_request(Method::Post, url, Body::Form { fields })
}

pub(crate) fn require_shape(value: &Value, keys: &[&str]) -> Result<()> {
    if !keys.iter().any(|key| value.get(*key).is_some()) {
        return Err(Error::Protocol("response is missing its expected fields"));
    }
    Ok(())
}

pub(crate) fn member(cx: &Context, fields: &mut Fields) -> Result<()> {
    field(
        fields,
        "user_id",
        cx.confirm_id().ok_or(Error::AuthenticationRequired)?,
    );
    Ok(())
}

pub(crate) fn writer(
    cx: &Context,
    fields: &mut Fields,
    nickname: Option<&str>,
    password: &str,
    encode_nickname: bool,
) -> Result<()> {
    match &cx.session {
        Session::Member(value) => field(fields, "user_id", value.confirm_id()),
        Session::Guest(value) => {
            if value.password.expose().is_empty() {
                return Err(Error::WriterRequired);
            }
            if let Some(key) = nickname {
                if value.nickname.trim().is_empty() {
                    return Err(Error::WriterRequired);
                }
                field(
                    fields,
                    key,
                    if encode_nickname {
                        percent_encode(&value.nickname)
                    } else {
                        value.nickname.clone()
                    },
                );
            }
            field(fields, password, value.password.expose());
        }
        Session::Anonymous => return Err(Error::WriterRequired),
    }
    Ok(())
}

pub(crate) fn token(cx: &Context, fields: &mut Fields) {
    optional(fields, "client_token", cx.client_token());
}

pub fn percent_encode(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}
