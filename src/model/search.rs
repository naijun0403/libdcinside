use super::{Gallery, wire};
use crate::{GalleryId, PostId};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct GallerySearchResult {
    #[serde(default, deserialize_with = "wire::list")]
    pub gall_list: Vec<Gallery>,
    #[serde(default, deserialize_with = "wire::list")]
    pub recomm_list: Vec<Gallery>,
    #[serde(default, deserialize_with = "wire::list")]
    pub main_gall: Vec<Gallery>,
    #[serde(default, deserialize_with = "wire::list")]
    pub minor_gall: Vec<Gallery>,
    #[serde(default, deserialize_with = "wire::list")]
    pub main_recomm_gall: Vec<Gallery>,
    #[serde(default, deserialize_with = "wire::list")]
    pub minor_recomm_gall: Vec<Gallery>,
}

impl GallerySearchResult {
    pub fn galleries(&self) -> impl Iterator<Item = &Gallery> {
        let legacy = self.gall_list.is_empty();
        self.gall_list
            .iter()
            .chain(self.main_gall.iter().filter(move |_| legacy))
            .chain(self.minor_gall.iter().filter(move |_| legacy))
    }

    pub fn recommendations(&self) -> impl Iterator<Item = &Gallery> {
        let legacy = self.recomm_list.is_empty();
        self.recomm_list
            .iter()
            .chain(self.main_recomm_gall.iter().filter(move |_| legacy))
            .chain(self.minor_recomm_gall.iter().filter(move |_| legacy))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct SearchResult {
    #[serde(flatten)]
    pub galleries: GallerySearchResult,
    #[serde(default, deserialize_with = "wire::list")]
    pub board: Vec<SearchPost>,
    #[serde(default, deserialize_with = "wire::list")]
    pub list: Vec<SearchPost>,
    #[serde(default, deserialize_with = "wire::list")]
    pub today: Vec<SearchPost>,
    #[serde(default, deserialize_with = "wire::list")]
    pub wiki: Vec<WikiResult>,
    #[serde(default, deserialize_with = "wire::list")]
    pub realtime: Vec<RealtimeResult>,
}

impl SearchResult {
    pub fn posts(&self) -> &[SearchPost] {
        if self.board.is_empty() {
            &self.list
        } else {
            &self.board
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct WikiResult {
    pub title: String,
    #[serde(default, rename = "gall_name", deserialize_with = "wire::text")]
    pub gallery_title: String,
    pub url: String,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct RealtimeResult {
    #[serde(deserialize_with = "wire::number")]
    pub rank: u64,
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct SearchPost {
    #[serde(rename = "id")]
    pub gallery: GalleryId,
    #[serde(rename = "no")]
    pub id: PostId,
    #[serde(deserialize_with = "wire::text")]
    pub title: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub content: String,
    #[serde(default, rename = "gall_name", deserialize_with = "wire::text")]
    pub gallery_title: String,
    #[serde(default, rename = "regdate", deserialize_with = "wire::text")]
    pub date_time: String,
}
