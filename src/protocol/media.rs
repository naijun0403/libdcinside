use super::{Endpoint, field, json_output, optional};
use crate::{
    Context, Error, GalleryId, Result, SecretString,
    http::{Body, Method, Request},
    model::{
        ExistingMovie, MediaFile, MovieOptions, MutationResult, RegisteredMovie, UploadedMovie,
        wire,
    },
};
use serde::Deserialize;

#[derive(Clone, Debug)]
pub struct CheckMovieUpload {
    pub gallery: GalleryId,
}

impl Endpoint for CheckMovieUpload {
    json_output!(MutationResult);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut url = cx.endpoints.app("api/chk_upload_restriction");
        url.query_pairs_mut()
            .append_pair("app_id", cx.app_id()?)
            .append_pair("id", self.gallery.as_str())
            .append_pair("mode", "movie");
        Ok(super::base_request(Method::Get, url, Body::Empty))
    }
}

#[derive(Clone, Debug)]
pub struct UploadMovie {
    pub gallery: GalleryId,
    pub file: MediaFile,
}

impl Endpoint for UploadMovie {
    type Output = UploadedMovie;
    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let movie: UploadedMovie = super::decode(body)?;
        if movie.file_id == 0 || movie.width == 0 || movie.height == 0 {
            return Err(Error::Protocol(
                "movie upload response is missing its file or dimensions",
            ));
        }
        Ok(movie)
    }
    fn request(&self, cx: &Context) -> Result<Request> {
        self.file.validate()?;
        if !self.file.content_type.starts_with("video/") {
            return Err(Error::InvalidInput {
                field: "movie",
                reason: "expected a video MIME type",
            });
        }
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        field(&mut fields, "thum_count", 1);
        let mut request = super::multipart(cx.endpoints.movie("movie_upload_v1.php"), fields);
        if let Body::Multipart { files, .. } = &mut request.body {
            files.push(self.file.part("avatar"));
        }
        Ok(request)
    }
}

#[derive(Clone, Debug)]
pub struct RegisterMovieInfo {
    pub gallery: GalleryId,
    pub movie: UploadedMovie,
    pub options: MovieOptions,
}

impl Endpoint for RegisterMovieInfo {
    type Output = RegisteredMovie;
    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        #[derive(Deserialize)]
        struct Reply {
            #[serde(rename = "mv_no", deserialize_with = "wire::number")]
            id: u64,
            #[serde(rename = "mv_token")]
            token: String,
            #[serde(default, rename = "mv_thumb", deserialize_with = "wire::text")]
            thumbnail: String,
        }
        let reply: Reply = super::decode(body)?;
        if reply.id == 0 || reply.token.is_empty() {
            return Err(Error::Protocol("invalid movie registration"));
        }
        Ok(RegisteredMovie {
            id: reply.id,
            file_id: self.movie.file_id,
            token: SecretString::new(reply.token),
            thumbnail: reply.thumbnail,
        })
    }
    fn request(&self, cx: &Context) -> Result<Request> {
        if self.movie.file_id == 0 || self.movie.width == 0 || self.movie.height == 0 {
            return Err(Error::InvalidInput {
                field: "movie",
                reason: "upload the movie before registering it",
            });
        }
        if self.options.tags.iter().any(|tag| tag.contains('|')) {
            return Err(Error::InvalidInput {
                field: "movie tags",
                reason: "tags must not contain |",
            });
        }
        let thumbnail = self
            .options
            .thumbnail
            .as_ref()
            .or_else(|| self.movie.thumbnails.first())
            .ok_or(Error::InvalidInput {
                field: "movie thumbnail",
                reason: "choose a thumbnail from the upload result",
            })?;
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        optional(&mut fields, "confirm_id", cx.confirm_id());
        field(
            &mut fields,
            "mv_allow_down",
            u8::from(self.options.allow_download),
        );
        field(&mut fields, "mv_thumb", thumbnail);
        field(&mut fields, "mv_width", self.movie.width);
        field(&mut fields, "mv_height", self.movie.height);
        field(&mut fields, "mv_desc", &self.options.description);
        field(&mut fields, "mv_tag", self.options.tags.join("|"));
        super::form(cx, "movie/insert-mvinfo", fields)
    }
}

#[derive(Clone, Debug)]
pub struct UpdateMovieInfo {
    pub gallery: GalleryId,
    pub movie: ExistingMovie,
}

impl Endpoint for UpdateMovieInfo {
    type Output = ExistingMovie;
    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        #[derive(Deserialize)]
        struct Reply {
            #[serde(deserialize_with = "wire::boolean")]
            result: bool,
            #[serde(default, rename = "mv_no", deserialize_with = "wire::optional_number")]
            id: Option<u64>,
            #[serde(default, rename = "mv_token", deserialize_with = "wire::optional_text")]
            token: Option<String>,
        }
        let reply: Reply = super::decode(body)?;
        if !reply.result {
            return Err(Error::Protocol("movie update failed"));
        }
        let mut movie = self.movie.clone();
        if let Some(id) = reply.id {
            movie.id = id;
        }
        if let Some(token) = reply.token {
            movie.token = SecretString::new(token);
        }
        movie.form_value()?;
        Ok(movie)
    }
    fn request(&self, cx: &Context) -> Result<Request> {
        if self.movie.gallery != self.gallery {
            return Err(Error::InvalidInput {
                field: "existing movie",
                reason: "movie belongs to another gallery",
            });
        }
        self.movie.form_value()?;
        if self.movie.tags.iter().any(|tag| tag.contains('|')) {
            return Err(Error::InvalidInput {
                field: "movie tags",
                reason: "tags must not contain |",
            });
        }
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        optional(&mut fields, "confirm_id", cx.confirm_id());
        field(&mut fields, "mv_no", self.movie.id);
        field(&mut fields, "mv_token", self.movie.token.expose());
        field(
            &mut fields,
            "mv_allow_down",
            u8::from(self.movie.allow_download),
        );
        field(&mut fields, "mv_desc", &self.movie.description);
        field(&mut fields, "mv_tag", self.movie.tags.join("|"));
        super::form(cx, "movie/modify-mvinfo", fields)
    }
}
