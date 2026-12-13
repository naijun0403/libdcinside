pub use crate::model::{GallerySearchResult, RealtimeResult, SearchPost, SearchResult, WikiResult};
use crate::{Client, Page, Pages, Result, client::Connection, protocol};

impl Client {
    pub fn search(&self, keyword: impl Into<String>) -> SearchQuery {
        SearchQuery {
            client: self.connection.clone(),
            request: protocol::Search {
                keyword: keyword.into(),
                page: None,
            },
        }
    }

    pub fn search_galleries(&self, keyword: impl Into<String>) -> GallerySearchQuery {
        GallerySearchQuery {
            client: self.connection.clone(),
            request: protocol::SearchGalleries {
                keyword: keyword.into(),
                page: None,
            },
        }
    }
}

#[must_use = "call send() or pages() to run the query"]
pub struct SearchQuery {
    client: Connection,
    pub(crate) request: protocol::Search,
}

impl SearchQuery {
    pub fn page(mut self, page: Page) -> Self {
        self.request.page = Some(page);
        self
    }

    pub(crate) async fn fetch(&self) -> Result<SearchResult> {
        self.client.run(&self.request).await
    }

    pub async fn send(self) -> Result<SearchResult> {
        self.fetch().await
    }

    pub fn pages(self) -> Pages<Self> {
        Pages::new(self)
    }
}

#[must_use = "call send() or pages() to run the query"]
pub struct GallerySearchQuery {
    client: Connection,
    pub(crate) request: protocol::SearchGalleries,
}

impl GallerySearchQuery {
    pub fn page(mut self, page: Page) -> Self {
        self.request.page = Some(page);
        self
    }

    pub(crate) async fn fetch(&self) -> Result<GallerySearchResult> {
        self.client.run(&self.request).await
    }

    pub async fn send(self) -> Result<GallerySearchResult> {
        self.fetch().await
    }

    pub fn pages(self) -> Pages<Self> {
        Pages::new(self)
    }
}
