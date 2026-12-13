use super::{Endpoint, Fields, field, json_output, optional};
use crate::{
    Context, Error, GalleryId, PostId, Result, SecretString,
    http::{Body, Request},
    model::{
        AiPollChanges, AiPollDraft, AiPollReference, AiPollRequest, MutationResult,
        PollFinishPrompt, PollOptions, PollPermission, PollReference, wire,
    },
};
use serde::Deserialize;

#[derive(Clone, Debug)]
pub struct CreatePoll {
    pub gallery: GalleryId,
    pub options: PollOptions,
}

impl Endpoint for CreatePoll {
    type Output = PollReference;
    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        #[derive(Deserialize)]
        struct Reply {
            #[serde(deserialize_with = "wire::boolean")]
            result: bool,
            vote_confirm: Option<serde_json::Value>,
            cause: Option<serde_json::Value>,
        }
        let reply: Reply = super::decode(body)?;
        if !reply.result {
            return Err(Error::Protocol("poll creation failed"));
        }
        let confirmation = reply
            .vote_confirm
            .as_ref()
            .and_then(wire::identifier)
            .or_else(|| reply.cause.as_ref().and_then(wire::identifier))
            .ok_or(Error::Protocol(
                "poll creation response is missing its confirmation",
            ))?;
        let mut poll = PollReference::new(confirmation)?;
        poll.title = self.options.title.clone();
        poll.end_date = self.options.end_date.clone();
        poll.gallery = Some(self.gallery.clone());
        Ok(poll)
    }
    fn request(&self, cx: &Context) -> Result<Request> {
        self.options.validate()?;
        let mut fields = poll_fields(cx, &self.gallery);
        field(&mut fields, "app_id", cx.app_id()?);
        super::token(cx, &mut fields);
        field(&mut fields, "title", &self.options.title);
        field(
            &mut fields,
            "multi",
            u8::from(self.options.max_choices.is_some()),
        );
        optional(&mut fields, "multi_cnt", self.options.max_choices);
        field(
            &mut fields,
            "preview",
            u8::from(self.options.preview_results),
        );
        let permission = PollPermission::from_code(&self.options.permission)
            .map(PollPermission::regular)
            .unwrap_or(&self.options.permission);
        field(&mut fields, "permission", permission);
        poll_end(&mut fields, self.options.end_date.as_deref())?;
        for (index, choice) in self.options.choices.iter().enumerate() {
            field(&mut fields, &format!("voteItem[{index}]"), &choice.text);
        }
        let mut request = super::multipart(cx.endpoints.upload("_app_vote_upload.php"), fields);
        if let Body::Multipart { files, .. } = &mut request.body {
            for (index, choice) in self.options.choices.iter().enumerate() {
                if let Some(image) = &choice.image {
                    files.push(image.part(format!("vote_img[{index}]")));
                }
            }
        }
        Ok(request)
    }
}

#[derive(Clone, Debug)]
pub struct UpdatePollEnd {
    pub gallery: GalleryId,
    pub post: PostId,
    pub poll: PollReference,
    pub end_date: Option<String>,
}

impl Endpoint for UpdatePollEnd {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        self.poll
            .validate_attachment(&self.gallery, Some(self.post))?;
        let mut fields = poll_fields(cx, &self.gallery);
        field(&mut fields, "no", self.post);
        field(&mut fields, "vote_confirm", self.poll.confirmation.expose());
        poll_end(&mut fields, self.end_date.as_deref())?;
        super::form(cx, "api/votemodify", fields)
    }
}

#[derive(Clone, Debug)]
pub struct CreateAiPoll {
    pub gallery: GalleryId,
    pub options: AiPollRequest,
}

impl Endpoint for CreateAiPoll {
    type Output = AiPollDraft;
    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        decode_ai_poll(body, &self.gallery, self.options.post)
    }
    fn request(&self, cx: &Context) -> Result<Request> {
        self.options.validate()?;
        let mut fields = poll_fields(cx, &self.gallery);
        field(&mut fields, "subject", &self.options.subject);
        field(&mut fields, "memo", &self.options.text);
        optional(&mut fields, "no", self.options.post);
        if let Some((gallery, post)) = &self.options.source {
            field(&mut fields, "src_gall_id", gallery);
            field(&mut fields, "src_no", post);
        }
        field(&mut fields, "multi", u8::from(self.options.multiple));
        field(
            &mut fields,
            "permission",
            ai_permission(&self.options.permission),
        );
        optional(&mut fields, "ends_at", self.options.end_date.as_deref());
        super::form(cx, "api/aivote/create", fields)
    }
}

#[derive(Clone, Debug)]
pub struct ReadAiPoll {
    pub gallery: GalleryId,
    pub poll: AiPollReference,
}

impl Endpoint for ReadAiPoll {
    type Output = AiPollDraft;
    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        decode_ai_poll(body, &self.gallery, self.poll.post)
    }
    fn request(&self, cx: &Context) -> Result<Request> {
        self.poll.validate_for(&self.gallery)?;
        let mut fields = poll_fields(cx, &self.gallery);
        field(&mut fields, "key", self.poll.key.expose());
        super::form(cx, "api/aivote/draft", fields)
    }
}

#[derive(Clone, Debug)]
pub struct SaveAiPoll {
    pub gallery: GalleryId,
    pub poll: AiPollReference,
    pub changes: AiPollChanges,
}

impl Endpoint for SaveAiPoll {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        self.poll.validate_for(&self.gallery)?;
        if self
            .changes
            .title
            .as_ref()
            .is_some_and(|title| title.trim().is_empty())
            || self
                .changes
                .permission
                .as_ref()
                .is_some_and(|permission| permission.trim().is_empty())
        {
            return Err(Error::InvalidInput {
                field: "AI poll changes",
                reason: "title and permission must not be empty",
            });
        }
        let mut fields = poll_fields(cx, &self.gallery);
        field(&mut fields, "key", self.poll.key.expose());
        optional(&mut fields, "title", self.changes.title.as_deref());
        optional(&mut fields, "multi", self.changes.multiple.map(u8::from));
        optional(
            &mut fields,
            "permission",
            self.changes.permission.as_deref().map(ai_permission),
        );
        optional(&mut fields, "ends_at", self.changes.end_date.as_deref());
        if let Some(options) = &self.changes.options {
            if options.len() < 2 || options.iter().any(|option| option.trim().is_empty()) {
                return Err(Error::InvalidInput {
                    field: "AI poll choices",
                    reason: "at least two nonempty choices are required",
                });
            }
            for (index, option) in options.iter().enumerate() {
                field(&mut fields, &format!("options[{index}]"), option);
            }
        }
        super::form(cx, "api/aivote/draft_save", fields)
    }
}

fn ai_permission(value: &str) -> &str {
    PollPermission::from_code(value)
        .map(PollPermission::ai)
        .unwrap_or(value)
}

fn poll_fields(cx: &Context, gallery: &GalleryId) -> Fields {
    let mut fields = Vec::new();
    field(&mut fields, "id", gallery);
    optional(&mut fields, "user_id", cx.confirm_id());
    fields
}

fn poll_end(fields: &mut Fields, date: Option<&str>) -> Result<()> {
    if date.is_some_and(|value| value.trim().is_empty()) {
        return Err(Error::InvalidInput {
            field: "poll end date",
            reason: "use None to remove the end date",
        });
    }
    field(fields, "end_date_set", u8::from(date.is_some()));
    optional(fields, "end_date", date);
    Ok(())
}

fn decode_ai_poll(body: &[u8], gallery: &GalleryId, post: Option<PostId>) -> Result<AiPollDraft> {
    let mut poll: AiPollDraft = super::decode(body)?;
    poll.gallery = Some(gallery.clone());
    poll.post = post;
    if poll.key.expose().trim().is_empty() {
        return Err(Error::Protocol("AI poll draft is missing its key"));
    }
    Ok(poll)
}

#[derive(Clone, Debug)]
pub struct FinishPoll {
    pub prompt: PollFinishPrompt,
    pub password: SecretString,
}

impl Endpoint for FinishPoll {
    type Output = MutationResult;

    fn request(&self, cx: &Context) -> Result<Request> {
        if self.prompt.poll_id.trim().is_empty()
            || self.prompt.poll_key.expose().trim().is_empty()
            || self.password.expose().is_empty()
        {
            return Err(Error::InvalidInput {
                field: "poll finish",
                reason: "poll ID, key and password are required",
            });
        }
        let mut fields = Vec::new();
        field(&mut fields, "con_key", self.prompt.poll_key.expose());
        field(&mut fields, "poll", &self.prompt.poll_id);
        field(&mut fields, "pw", self.password.expose());
        Ok(super::urlencoded(
            cx.endpoints.mobile("poll/finish"),
            fields,
        ))
    }

    fn decode(&self, body: &[u8]) -> Result<MutationResult> {
        #[derive(Deserialize)]
        struct Reply {
            result: String,
            #[serde(default, deserialize_with = "wire::optional_text")]
            msg: Option<String>,
        }
        let reply: Reply = serde_json::from_value(super::single_object(body)?)?;
        if reply.result.trim().is_empty() {
            return Err(Error::Protocol("missing poll finish status"));
        }
        if !reply.result.eq_ignore_ascii_case("success") {
            return Err(Error::Api {
                cause: reply.result,
                message: reply.msg,
                status: None,
            });
        }
        Ok(MutationResult {
            result: true,
            cause: None,
            message: reply.msg,
            status: Some(reply.result),
        })
    }
}
