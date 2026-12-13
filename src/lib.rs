#![doc = include_str!("../README.md")]
#![doc = include_str!("../docs/handles.md")]

#[cfg(all(feature = "app-registration", not(target_arch = "wasm32")))]
mod bootstrap;
mod client;
pub mod comment;
mod config;
mod error;
pub mod gallery;
pub mod http;
mod id;
pub mod management;
#[cfg(feature = "raw")]
pub mod model;
#[cfg(not(feature = "raw"))]
mod model;
mod pagination;
pub mod poll;
pub mod post;
#[cfg(feature = "raw")]
pub mod protocol;
#[cfg(not(feature = "raw"))]
mod protocol;
pub mod search;
mod session;

pub use client::{Client, ClientBuilder};
pub use config::{AppIdentity, AppRegistration, Context, Endpoints, ReadRoute};
pub use error::{Error, Result};
pub use gallery::GalleryClient;
pub use id::{CommentId, GalleryId, Page, PostId};
pub use management::ManagementClient;
pub use model::MutationResult;
pub use pagination::Pages;
pub use session::{Guest, MemberSession, SecretString, Session};
pub use url::Url;

pub mod home {
    pub use crate::model::{HomePage, HomePost};
}

pub mod media {
    pub use crate::model::{
        AiImage, ExistingMovie, MediaFile, MovieOptions, RegisteredMovie, UploadedMovie,
    };
}

pub mod dccon {
    #[derive(Clone, Debug)]
    pub struct DcconTag {
        pub(crate) html: String,
        pub(crate) detail_id: u64,
    }

    impl DcconTag {
        pub fn html(&self) -> &str {
            &self.html
        }
        pub fn detail_id(&self) -> u64 {
            self.detail_id
        }
    }

    pub use crate::model::{Dccon, DcconDetail, DcconList, DcconPackage};
}

pub mod auth {
    pub use crate::model::MyGalleries;
    pub use crate::{AppIdentity, AppRegistration, Guest, MemberSession, SecretString, Session};
}

pub mod prelude {
    pub use crate::comment::{Color, CommentHandle, CommentSort, Comments, NewComment, TextCon};
    pub use crate::dccon::DcconTag;
    pub use crate::media::MediaFile;
    pub use crate::poll::{
        AiDeadline, AiPoll, AiPollEdit, Poll, PollChoice, PollDeadline, PollPermission,
    };
    pub use crate::post::{ContentBlock, EditPost, NewPost, PostHandle, PostPrivacy, SearchField};
    pub use crate::{Client, CommentId, GalleryClient, GalleryId, Page, PostId, Session};
}
