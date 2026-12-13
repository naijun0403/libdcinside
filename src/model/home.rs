use super::{Gallery, wire};
use crate::{GalleryId, PostId};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct HomePage {
    #[serde(default, deserialize_with = "wire::list")]
    pub hit: Vec<HomePost>,
    #[serde(default, deserialize_with = "wire::list")]
    pub best: Vec<HomePost>,
    #[serde(default, deserialize_with = "wire::list")]
    pub bestfix: Vec<HomePost>,
    #[serde(default, deserialize_with = "wire::list")]
    pub issuezoom: Vec<HomePost>,
    #[serde(default, deserialize_with = "wire::list")]
    pub livebest: Vec<HomePost>,
    #[serde(default, deserialize_with = "wire::list")]
    pub new_gallery: Vec<Gallery>,
}

impl HomePage {
    pub fn best_posts(&self) -> &[HomePost] {
        if self.best.is_empty() {
            &self.bestfix
        } else {
            &self.best
        }
    }

    pub fn issue_posts(&self) -> &[HomePost] {
        if self.issuezoom.is_empty() {
            &self.livebest
        } else {
            &self.issuezoom
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct HomePost {
    #[serde(rename = "id")]
    pub gallery: GalleryId,
    #[serde(rename = "no")]
    pub id: PostId,
    pub title: String,
    #[serde(
        default,
        rename = "gall_name",
        deserialize_with = "wire::optional_text"
    )]
    pub gallery_title: Option<String>,
    #[serde(default, deserialize_with = "wire::text")]
    pub thumbnail: String,
}
