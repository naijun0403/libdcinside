use super::{Endpoint, field, json_output, optional};
use crate::{
    Context, GalleryId, Page, Result,
    http::{Body, Method, Request},
    model::{
        GalleryKind, GallerySearchResult, HomePage, MinorGalleryInfo, RankDirection, RankingItem,
        SearchResult, wire,
    },
};
use serde::Deserialize;

#[derive(Clone, Debug)]
pub struct SearchGalleries {
    pub keyword: String,
    pub page: Option<Page>,
}

#[derive(Clone, Copy, Debug)]
pub struct ReadHome;

impl Endpoint for ReadHome {
    type Output = HomePage;
    fn request(&self, cx: &Context) -> Result<Request> {
        Ok(super::base_request(
            Method::Get,
            cx.endpoints.main("json3/main_content_new.php"),
            Body::Empty,
        ))
    }
    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let value = super::single(body)?;
        super::require_shape(
            &value,
            &[
                "hit",
                "best",
                "bestfix",
                "issuezoom",
                "livebest",
                "new_gallery",
            ],
        )?;
        Ok(serde_json::from_value(value)?)
    }
}

impl Endpoint for SearchGalleries {
    type Output = GallerySearchResult;
    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let value = super::single(body)?;
        super::require_shape(
            &value,
            &[
                "gall_list",
                "recomm_list",
                "main_gall",
                "minor_gall",
                "main_recomm_gall",
                "minor_recomm_gall",
            ],
        )?;
        Ok(serde_json::from_value(value)?)
    }
    fn request(&self, cx: &Context) -> Result<Request> {
        search(cx, &self.keyword, self.page, "gall_name")
    }
}

#[derive(Clone, Debug)]
pub struct Search {
    pub keyword: String,
    pub page: Option<Page>,
}

impl Endpoint for Search {
    type Output = SearchResult;
    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let value = super::single(body)?;
        super::require_shape(
            &value,
            &[
                "gall_list",
                "recomm_list",
                "main_gall",
                "minor_gall",
                "board",
                "list",
                "today",
                "wiki",
                "realtime",
            ],
        )?;
        Ok(serde_json::from_value(value)?)
    }
    fn request(&self, cx: &Context) -> Result<Request> {
        search(cx, &self.keyword, self.page, "search_main")
    }
}

fn search(cx: &Context, keyword: &str, page: Option<Page>, mode: &str) -> Result<Request> {
    if keyword.trim().is_empty() {
        return Err(crate::Error::InvalidInput {
            field: "keyword",
            reason: "must not be empty",
        });
    }
    let mut fields = Vec::new();
    field(&mut fields, "keyword", keyword);
    field(&mut fields, "search_type", mode);
    optional(&mut fields, "page", page);
    optional(&mut fields, "confirm_id", cx.confirm_id());
    super::form(cx, "api/_total_search_new.php", fields)
}

#[derive(Clone, Debug)]
pub struct ReadMinorGalleryInfo {
    pub gallery: GalleryId,
}

impl Endpoint for ReadMinorGalleryInfo {
    json_output!(MinorGalleryInfo);
    fn request(&self, cx: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        field(&mut fields, "id", &self.gallery);
        optional(&mut fields, "user_id", cx.confirm_id());
        super::form(cx, "api/minor_info", fields)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rankings {
    pub kind: GalleryKind,
}

#[derive(Deserialize)]
struct WireRank {
    id: GalleryId,
    #[serde(
        default,
        alias = "category",
        alias = "ko_name",
        deserialize_with = "wire::text"
    )]
    title: String,
    #[serde(default, deserialize_with = "wire::text")]
    link: String,
    #[serde(default, deserialize_with = "wire::number")]
    num: u64,
    #[serde(default, deserialize_with = "wire::signed")]
    rank: i64,
    #[serde(default, deserialize_with = "wire::signed")]
    rank_updown: i64,
    #[serde(default, deserialize_with = "wire::text")]
    rank_type: String,
}

impl Endpoint for Rankings {
    type Output = Vec<RankingItem>;
    fn request(&self, cx: &Context) -> Result<Request> {
        let path = match self.kind {
            GalleryKind::Major => "json1/ranking_gallery.php",
            GalleryKind::Minor => "json1/mgallmain/mgallery_ranking.php",
            GalleryKind::Mini => "json1/migallmain/migallery_ranking.php",
        };
        Ok(super::base_request(
            Method::Get,
            cx.endpoints.main(path),
            Body::Empty,
        ))
    }

    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let value = super::json(body)?;
        if value.is_object() {
            super::check_failure(&value)?;
        }
        let items: Vec<WireRank> = serde_json::from_value(value)?;
        items
            .into_iter()
            .map(|item| {
                let (rank, change) = if self.kind == GalleryKind::Major {
                    (item.num, item.rank)
                } else {
                    (
                        u64::try_from(item.rank)
                            .map_err(|_| crate::Error::Protocol("negative ranking"))?,
                        item.rank_updown,
                    )
                };
                let direction = match item.rank_type.as_str() {
                    "up" => RankDirection::Up,
                    "down" => RankDirection::Down,
                    "stop" => RankDirection::Same,
                    _ => RankDirection::Unknown(item.rank_type),
                };
                Ok(RankingItem {
                    gallery: item.id,
                    title: item.title,
                    url: item.link,
                    rank,
                    change,
                    direction,
                })
            })
            .collect()
    }
}
