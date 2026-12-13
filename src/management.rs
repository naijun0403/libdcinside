pub use crate::model::ManagementResult;
pub use crate::protocol::{
    BlockOptions, BlockReason, GuestRestrictions, ImageRestrictionTarget, RestrictionDeadline,
};
use crate::{
    CommentId, GalleryId, PostId, Result, Url,
    client::Connection,
    model::MutationResult,
    protocol::{self, PostManagement},
};

/// Retrying a notice or recommendation toggle can undo the first request.
#[derive(Clone)]
pub struct ManagementClient {
    pub(crate) client: Connection,
    pub(crate) gallery: GalleryId,
}

impl ManagementClient {
    async fn manage(&self, post: PostId, action: PostManagement) -> Result<ManagementResult> {
        self.client
            .run(&protocol::ManagePost {
                gallery: self.gallery.clone(),
                post,
                action,
            })
            .await
    }

    pub async fn change_head_text(&self, post: PostId, head_id: u64) -> Result<ManagementResult> {
        self.manage(post, PostManagement::HeadText(head_id)).await
    }

    pub async fn toggle_notice(&self, post: PostId) -> Result<ManagementResult> {
        self.manage(post, PostManagement::ToggleNotice).await
    }

    pub async fn toggle_recommended(&self, post: PostId) -> Result<ManagementResult> {
        self.manage(post, PostManagement::ToggleRecommended).await
    }

    pub async fn block_user(&self, post: PostId, options: BlockOptions) -> Result<MutationResult> {
        self.client
            .run(&protocol::BlockUser {
                gallery: self.gallery.clone(),
                post,
                options,
            })
            .await
    }

    pub async fn restrict_guests(&self, restrictions: GuestRestrictions) -> Result<MutationResult> {
        self.client
            .run(&protocol::RestrictGuests {
                gallery: self.gallery.clone(),
                restrictions,
            })
            .await
    }

    pub fn link(&self) -> Result<Url> {
        protocol::management_link(self.client.context()?, &self.gallery)
    }

    pub fn block_user_link(&self, post: PostId, comment: Option<CommentId>) -> Result<Url> {
        protocol::block_user_link(self.client.context()?, &self.gallery, post, comment)
    }

    pub fn user_agent(&self) -> &'static str {
        "dcinside.app"
    }
}
