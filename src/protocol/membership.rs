use super::{Endpoint, Fields, field, json_output, optional};
use crate::{
    Context, GalleryId, Result,
    http::Request,
    model::{JoinQuestion, JoinedMiniGalleries, ManagedGalleries, MutationResult},
};

fn request(cx: &Context, path: &str, mut fields: Fields) -> Result<Request> {
    super::member(cx, &mut fields)?;
    super::form(cx, path, fields)
}

#[derive(Clone, Copy, Debug)]
pub struct ReadManagedGalleries;

impl Endpoint for ReadManagedGalleries {
    json_output!(ManagedGalleries);
    fn request(&self, cx: &Context) -> Result<Request> {
        request(cx, "api/mymanageGallChk", Vec::new())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReadJoinedMiniGalleries;

impl Endpoint for ReadJoinedMiniGalleries {
    type Output = JoinedMiniGalleries;
    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let value = super::single(body)?;
        super::require_shape(
            &value,
            &["myjoinmini_in", "myjoinmini_hold", "myjoinmini_out"],
        )?;
        Ok(serde_json::from_value(value)?)
    }
    fn request(&self, cx: &Context) -> Result<Request> {
        request(cx, "api/myminijoinGallChk", Vec::new())
    }
}

#[derive(Clone, Debug)]
pub struct ReadJoinQuestion {
    pub gallery: GalleryId,
}

impl Endpoint for ReadJoinQuestion {
    json_output!(JoinQuestion);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        request(cx, "api/memberjoin", fields)
    }
}

#[derive(Clone, Debug)]
pub struct JoinMiniGallery {
    pub gallery: GalleryId,
    pub answer: Option<String>,
}

impl Endpoint for JoinMiniGallery {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        optional(&mut fields, "question_memo", self.answer.as_deref());
        request(cx, "api/memberjoin_ok", fields)
    }
}

#[derive(Clone, Debug)]
pub struct LeaveMiniGallery {
    pub gallery: GalleryId,
}

impl Endpoint for LeaveMiniGallery {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        request(cx, "api/memberout_ok", fields)
    }
}
