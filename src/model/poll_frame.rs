use super::{AiPollDraft, PostBody, wire};
use crate::{Error, Result, SecretString, Url};
use html5ever::tokenizer::{
    BufferQueue, StartTag, Tag, TagToken, Token, TokenSink, TokenSinkResult, Tokenizer, states,
};
use serde_json::Value;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PollKind {
    Regular,
    Ai,
}

#[derive(Clone)]
pub struct PollFrame {
    pub kind: PollKind,
    id: Option<String>,
    url: Url,
    draft_key: Option<SecretString>,
}

impl fmt::Debug for PollFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PollFrame")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug)]
pub struct PollFinishPrompt {
    pub poll_id: String,
    pub poll_key: SecretString,
}

#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum PollEvent {
    Resize {
        height: u32,
    },
    LoginRequired,
    EditRequested,
    ShowImage(Url),
    /// Ask the author to confirm closure before submitting.
    FinishRequested(PollFinishPrompt),
}

impl AiPollDraft {
    pub fn preview_frame(&self) -> Option<PollFrame> {
        let url = poll_url(&self.frame)?;
        if self.key.expose().trim().is_empty() || !ai_path(&url) {
            return None;
        }
        Some(PollFrame {
            kind: PollKind::Ai,
            id: Some("aivote_draft".into()),
            url,
            draft_key: Some(self.key.clone()),
        })
    }
}

fn poll_url(src: &str) -> Option<Url> {
    let src = src.trim();
    let mut url = if src.starts_with('/') {
        Url::parse("https://m.dcinside.com/").ok()?.join(src).ok()?
    } else {
        Url::parse(src).ok()?
    };
    let host = url.host_str()?;
    let domain = ["www.", "m.", "gall.", "minigall."]
        .iter()
        .find_map(|prefix| host.strip_prefix(prefix))
        .unwrap_or(host);
    if !matches!(domain, "dcinside.com" | "dcinside.co.kr" | "dcinside.net")
        || !matches!(url.scheme(), "https" | "http")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    url.set_scheme("https").ok()?;
    Some(url)
}

fn ai_path(url: &Url) -> bool {
    url.path()
        .split('/')
        .any(|part| matches!(part, "aivote" | "poll" | "ai_vote" | "aipoll" | "ai-poll"))
}

impl PostBody {
    pub fn poll_frames(&self) -> Vec<PollFrame> {
        let mut input = BufferQueue::default();
        input.push_back(self.html.as_str().into());
        let mut tokenizer = Tokenizer::new(Frames::default(), Default::default());
        let _ = tokenizer.feed(&mut input);
        tokenizer.end();
        tokenizer.sink.frames
    }
}

impl PollFrame {
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    pub fn url(&self) -> &Url {
        &self.url
    }

    /// Send only to the draft window and its exact origin.
    pub fn draft_refresh_message(&self) -> Option<SecretString> {
        let key = self.draft_key.as_ref()?.expose();
        Some(
            serde_json::json!({"dcKey": "aivote_refresh", "key": key})
                .to_string()
                .into(),
        )
    }

    fn from_tag(tag: &Tag) -> Option<Self> {
        let attr = |name: &str| {
            tag.attrs
                .iter()
                .find(|attr| attr.name.local.as_ref() == name)
                .map(|attr| attr.value.as_ref())
        };
        let url = poll_url(attr("src")?)?;
        let id = attr("id").filter(|id| !id.is_empty());
        let path = url.path().trim_end_matches('/');
        let ai = id.is_some_and(|id| id.starts_with("aivote_iframe_"));
        let kind = match path {
            "/board/poll/vote" | "/poll" if !ai => PollKind::Regular,
            _ if ai && ai_path(&url) => PollKind::Ai,
            _ => return None,
        };
        Some(Self {
            kind,
            url,
            id: id.map(str::to_owned),
            draft_key: None,
        })
    }

    /// Verify the source window before passing its origin and message here.
    pub fn event(&self, origin: &str, json: &[u8]) -> Result<Option<PollEvent>> {
        if origin != self.url.origin().ascii_serialization() {
            return Ok(None);
        }
        let message: Value = serde_json::from_slice(json)?;
        if !message["iFrameId"].is_null()
            && (!message["iFrameId"].is_string() || message["iFrameId"].as_str() != self.id())
        {
            return Ok(None);
        }
        let Some(event) = message["dcKey"].as_str() else {
            return Ok(None);
        };
        if let Some(key) = &self.draft_key {
            if message["key"].as_str() != Some(key.expose()) {
                return Ok(None);
            }
            return match event {
                "aivote_height" => resize(&message["height"]).map(Some),
                "aivote_edit" => Ok(Some(PollEvent::EditRequested)),
                _ => Ok(None),
            };
        }
        let invalid = || Error::Protocol("invalid poll event");
        Ok(Some(match event {
            "voteframe" => resize(&message["height"])?,
            "votelogin" => PollEvent::LoginRequired,
            "showVoteImg" => {
                let url = Url::parse(message["imageUrl"].as_str().ok_or_else(invalid)?)
                    .map_err(|_| invalid())?;
                if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some()
                {
                    return Err(invalid());
                }
                PollEvent::ShowImage(url)
            }
            "votefinish_pw" if self.kind == PollKind::Regular => {
                PollEvent::FinishRequested(PollFinishPrompt {
                    poll_id: wire::identifier(&message["pollId"]).ok_or_else(invalid)?,
                    poll_key: message["pollKey"]
                        .as_str()
                        .filter(|key| !key.trim().is_empty())
                        .ok_or_else(invalid)?
                        .into(),
                })
            }
            _ => return Ok(None),
        }))
    }
}

fn resize(value: &Value) -> Result<PollEvent> {
    let height = match value {
        Value::String(text) => text.parse::<u32>().ok(),
        Value::Number(n) => n.as_u64().and_then(|n| n.try_into().ok()),
        _ => None,
    };
    height
        .filter(|n| *n > 0)
        .map(|height| PollEvent::Resize { height })
        .ok_or(Error::Protocol("invalid poll frame height"))
}

#[derive(Default)]
struct Frames {
    frames: Vec<PollFrame>,
    templates: usize,
}

impl TokenSink for Frames {
    type Handle = ();

    fn process_token(&mut self, token: Token, _: u64) -> TokenSinkResult<()> {
        use TokenSinkResult::{Continue, RawData};
        let TagToken(tag) = token else {
            return Continue;
        };
        if tag.kind != StartTag {
            if tag.name.as_ref() == "template" {
                self.templates = self.templates.saturating_sub(1);
            }
            return Continue;
        }
        match tag.name.as_ref() {
            "template" => self.templates += 1,
            "script" => return RawData(states::ScriptData),
            "style" | "xmp" | "noscript" | "noembed" | "noframes" => {
                return RawData(states::Rawtext);
            }
            "title" | "textarea" => return RawData(states::Rcdata),
            "plaintext" => return TokenSinkResult::Plaintext,
            "iframe" => {
                if self.templates == 0
                    && !tag.attrs.iter().any(|a| a.name.local.as_ref() == "srcdoc")
                {
                    self.frames.extend(PollFrame::from_tag(&tag));
                }
                return RawData(states::Rawtext);
            }
            _ => {}
        }
        Continue
    }
}
