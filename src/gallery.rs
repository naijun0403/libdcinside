pub use crate::model::{
    Gallery, GalleryInfo, GalleryKind, HeadText, JoinQuestion, JoinedMiniGalleries,
    ManagedGalleries, ManagedGallery, Manager, MiniGalleryInfo, MiniMembership, MinorGalleryInfo,
    RankDirection, RankingItem,
};
use crate::{
    GalleryId, Result,
    client::Connection,
    model::*,
    poll::{AiPoll, Poll},
    protocol,
};

#[derive(Clone)]
pub struct GalleryClient {
    pub(crate) client: Connection,
    pub(crate) gallery: GalleryId,
}

impl GalleryClient {
    pub fn id(&self) -> &GalleryId {
        &self.gallery
    }

    pub async fn info(&self) -> Result<MinorGalleryInfo> {
        self.client
            .run(&protocol::ReadMinorGalleryInfo {
                gallery: self.gallery.clone(),
            })
            .await
    }

    pub async fn join_question(&self) -> Result<JoinQuestion> {
        self.client
            .run(&protocol::ReadJoinQuestion {
                gallery: self.gallery.clone(),
            })
            .await
    }

    pub async fn join_mini(&self, answer: Option<String>) -> Result<MutationResult> {
        self.client
            .run(&protocol::JoinMiniGallery {
                gallery: self.gallery.clone(),
                answer,
            })
            .await
    }

    pub async fn leave_mini(&self) -> Result<MutationResult> {
        self.client
            .run(&protocol::LeaveMiniGallery {
                gallery: self.gallery.clone(),
            })
            .await
    }

    pub fn management(&self) -> crate::ManagementClient {
        crate::ManagementClient {
            client: self.client.clone(),
            gallery: self.gallery.clone(),
        }
    }

    pub async fn upload_movie(
        &self,
        file: MediaFile,
        options: MovieOptions,
    ) -> Result<RegisteredMovie> {
        let upload = protocol::UploadMovie {
            gallery: self.gallery.clone(),
            file,
        };
        protocol::Endpoint::request(&upload, self.client.context()?)?;
        if options.tags.iter().any(|tag| tag.contains('|')) {
            return Err(crate::Error::InvalidInput {
                field: "movie tags",
                reason: "tags must not contain |",
            });
        }
        self.client
            .run(&protocol::CheckMovieUpload {
                gallery: self.gallery.clone(),
            })
            .await?;
        let movie = self.client.run(&upload).await?;
        self.client
            .run(&protocol::RegisterMovieInfo {
                gallery: self.gallery.clone(),
                movie,
                options,
            })
            .await
    }

    pub async fn update_movie(&self, movie: ExistingMovie) -> Result<ExistingMovie> {
        self.client
            .run(&protocol::UpdateMovieInfo {
                gallery: self.gallery.clone(),
                movie,
            })
            .await
    }

    pub async fn create_poll(&self, options: Poll) -> Result<PollReference> {
        self.client
            .run(&protocol::CreatePoll {
                gallery: self.gallery.clone(),
                options: options.into(),
            })
            .await
    }

    pub async fn create_ai_poll(&self, options: AiPoll) -> Result<AiPollDraft> {
        self.client
            .run(&protocol::CreateAiPoll {
                gallery: self.gallery.clone(),
                options: options.into(),
            })
            .await
    }

    pub async fn ai_poll(&self, poll: &AiPollReference) -> Result<AiPollDraft> {
        self.client
            .run(&protocol::ReadAiPoll {
                gallery: self.gallery.clone(),
                poll: poll.clone(),
            })
            .await
    }
}
