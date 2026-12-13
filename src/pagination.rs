use crate::{
    GalleryId, Page, PostId, Result,
    comment::{CommentQuery, Comments},
    model::PostList,
    post::PostQuery,
    search::{GallerySearchQuery, GallerySearchResult, SearchQuery, SearchResult},
};

#[derive(PartialEq)]
enum Key {
    Local(u64),
    Post(GalleryId, PostId),
    Gallery(GalleryId),
    Url(String),
}

/// Errors leave the cursor unchanged. An empty or repeated page ends pagination.
#[must_use]
pub struct Pages<Q> {
    query: Q,
    previous: Vec<Key>,
    done: bool,
}

impl<Q> Pages<Q> {
    pub(crate) fn new(query: Q) -> Self {
        Self {
            query,
            previous: Vec::new(),
            done: false,
        }
    }

    fn accept(&mut self, ids: impl Iterator<Item = Key>) -> bool {
        let ids: Vec<_> = ids.collect();
        if ids.is_empty() || self.previous == ids {
            self.done = true;
            return false;
        }
        self.previous = ids;
        true
    }
}

fn next_page(page: Page) -> Option<Page> {
    Page::new(page.get().checked_add(1)?).ok()
}

impl Pages<PostQuery> {
    pub async fn next(&mut self) -> Result<Option<PostList>> {
        if self.done {
            return Ok(None);
        }
        let page = self.query.fetch().await?;
        if !self.accept(page.iter().map(|post| Key::Local(post.id.get()))) {
            return Ok(None);
        }
        let options = &mut self.query.request.options;
        if let Some(next) = next_page(options.page) {
            options.page = next;
            if let Some(position) = &page.ser_pos {
                options.search_position = Some(position.clone());
            }
            options.last_head_number.clone_from(&page.last_head_number);
        } else {
            self.done = true;
        }
        Ok(Some(page))
    }
}

impl Pages<CommentQuery> {
    pub async fn next(&mut self) -> Result<Option<Comments>> {
        if self.done {
            return Ok(None);
        }
        let page = self.query.fetch().await?;
        if !self.accept(page.iter().map(|comment| Key::Local(comment.id.get()))) {
            return Ok(None);
        }
        let options = &mut self.query.request.options;
        let current = if page.page == 0 {
            Some(options.page.unwrap_or_default())
        } else {
            u32::try_from(page.page)
                .ok()
                .and_then(|n| Page::new(n).ok())
        };
        let next = current
            .and_then(next_page)
            .filter(|p| page.total_page == 0 || u64::from(p.get()) <= page.total_page);
        self.done = next.is_none();
        options.page = next;
        options.focus = None;
        Ok(Some(page))
    }
}

fn gallery_keys(page: &GallerySearchResult) -> impl Iterator<Item = Key> + '_ {
    page.galleries()
        .chain(page.recommendations())
        .map(|g| Key::Gallery(g.id.clone()))
}

impl Pages<GallerySearchQuery> {
    pub async fn next(&mut self) -> Result<Option<GallerySearchResult>> {
        if self.done {
            return Ok(None);
        }
        let page = self.query.fetch().await?;
        if !self.accept(gallery_keys(&page)) {
            return Ok(None);
        }
        self.query.request.page = next_page(self.query.request.page.unwrap_or_default());
        self.done = self.query.request.page.is_none();
        Ok(Some(page))
    }
}

impl Pages<SearchQuery> {
    pub async fn next(&mut self) -> Result<Option<SearchResult>> {
        if self.done {
            return Ok(None);
        }
        let page = self.query.fetch().await?;
        let accepted = if page.posts().is_empty() {
            self.accept(
                gallery_keys(&page.galleries)
                    .chain(
                        page.today
                            .iter()
                            .map(|p| Key::Post(p.gallery.clone(), p.id)),
                    )
                    .chain(page.wiki.iter().map(|w| Key::Url(w.url.clone())))
                    .chain(page.realtime.iter().map(|r| Key::Url(r.url.clone()))),
            )
        } else {
            self.accept(
                page.posts()
                    .iter()
                    .map(|p| Key::Post(p.gallery.clone(), p.id)),
            )
        };
        if !accepted {
            return Ok(None);
        }
        self.query.request.page = next_page(self.query.request.page.unwrap_or_default());
        self.done = self.query.request.page.is_none();
        Ok(Some(page))
    }
}
