use super::{Endpoint, field, json_output};
use crate::{
    Context, GalleryId, Result, SecretString,
    http::Request,
    model::{LoginResult, MutationResult, MyGalleries},
};

#[derive(Clone, Debug)]
pub struct Login {
    pub username: String,
    pub password: SecretString,
}

impl Endpoint for Login {
    json_output!(LoginResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        if self.username.trim().is_empty() || self.password.expose().is_empty() {
            return Err(crate::Error::InvalidInput {
                field: "login",
                reason: "username and password are required",
            });
        }
        let mut fields = Vec::new();
        field(&mut fields, "mode", "login_quick");
        field(&mut fields, "user_id", &self.username);
        field(&mut fields, "user_pw", self.password.expose());
        super::token(cx, &mut fields);
        Ok(super::urlencoded(cx.endpoints.auth("api/login"), fields))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReadMyGalleries;

impl Endpoint for ReadMyGalleries {
    json_output!(MyGalleries);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        super::member(cx, &mut fields)?;
        super::form(cx, "api/mygall.php", fields)
    }
}

#[derive(Clone, Debug)]
pub struct AddFavorite {
    pub gallery: GalleryId,
    pub title: String,
}

impl Endpoint for AddFavorite {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        super::member(cx, &mut fields)?;
        field(&mut fields, "mode", "favori_gall");
        field(&mut fields, "gall_id", &self.gallery);
        field(&mut fields, "gall_nm", &self.title);
        super::form(cx, "api/mygall_modify.php", fields)
    }
}
