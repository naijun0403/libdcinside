# API coverage

This table maps the 35 KotlinInside request classes to the Rust client. It excludes data transfer objects and asynchronous wrappers. App registration and login are separate operations. Each entry identifies an implemented call path. Live server behavior may differ.

| KotlinInside | Rust |
| --- | --- |
| `ArticleList` | `GalleryClient::posts` → `PostQuery::send` |
| `ArticleRead` | `GalleryClient::post`, `post_with` |
| `ArticleWrite` | `GalleryClient::create_post` → `NewPost::send` |
| `ArticleModify` | `GalleryClient::edit_draft` → `GalleryClient::save_post` |
| `ArticleDelete` | `PostHandle::delete` |
| `ArticleVote` | `PostHandle::upvote`, `PostHandle::downvote` |
| `ArticleHitUpvote` | `PostHandle::recommend_hit` |
| `ArticleReport` | `PostHandle::report_link` returns the report form URL |
| `CommentRead` | `PostHandle::comments` → `CommentQuery::send` |
| `CommentWrite` | `PostHandle::comment`, `CommentHandle::reply` |
| `CommentDelete` | `CommentHandle::delete` |
| `DCConList` | `Client::dccon_list` |
| `DCConDetail` | `Client::dccon_detail` |
| `DCConInsert` | `Client::insert_dccon` |
| `DCConBuy` | `Client::buy_dccon` |
| `GallerySearch` | `Client::search_galleries` → `GallerySearchQuery::send` |
| `TotalSearch` | `Client::search` → `SearchQuery::send` |
| `GalleryRanking` | `Client::rankings(GalleryKind::Major)` |
| `MinorGalleryRanking` | `Client::rankings(GalleryKind::Minor)` |
| `MiniGalleryRanking` | `Client::rankings(GalleryKind::Mini)` |
| `MinorGalleryInfo` | `GalleryClient::info` |
| `MainPage` | `Client::home` for featured posts and new galleries |
| `MovieUpload` | `GalleryClient::upload_movie` |
| `MyGall` | `Client::my_galleries` |
| `ModifyMyGall` | `Client::add_favorite` |
| `CheckManagedGallery` | `Client::managed_galleries` |
| `CheckJoinedMiniGallery` | `Client::joined_mini_galleries` |
| `JoinMiniGallery` | `GalleryClient::join_question`, `join_mini` |
| `QuitMiniGallery` | `GalleryClient::leave_mini` |
| `ChangeHeadText` | `ManagementClient::change_head_text` |
| `Notice` | `ManagementClient::toggle_notice` |
| `Recommend` | `ManagementClient::toggle_recommended` |
| `UserBlock` | `ManagementClient::block_user`, `block_user_link` |
| `NoMemberBlock` | `ManagementClient::restrict_guests` |
| `GallerySetting` | `ManagementClient::link` |

## Working with handles

Create a gallery with `client.gallery(id)?` and read a post with `gallery.post(id).await?`. The resulting handle retains the gallery and author metadata required for writes. A comment handle can outlive both the post and its page. Session or identity changes invalidate handles on that client. A previously cloned client remains independent.

Use `.send()` for one page or `.pages()` for lazy traversal of post lists, comments, site-wide searches and gallery searches. Site-wide results distinguish identical post numbers in different galleries.

## Additional operations in the 5.3.40 client

| Area | Entry points | Behavior |
| --- | --- | --- |
| Comment editing | `CommentHandle::edit_info`, `edit` | Read the original text and remaining edits as a member. A save issues one modification request. |
| Stickers | `TextCon::new`, `Client::insert_dccon`, `NewComment::big_dccon` | Send one sticker, a matching pair or a mixed pair in display order. |
| Post attachments | `EditPost::blocks`, `remove_image`, `replace` | Retain the original image slots and hashes until the last reference is removed. |
| Movie metadata | `GalleryClient::update_movie` | Update the description, tags and download setting. Reattach the returned reference. |
| Regular polls | `NewPost::poll`, `GalleryClient::create_poll`, `set_poll_deadline` | Upload image choices, configure multiple selections and previews, or change a closing time. |
| AI polls | `GalleryClient::create_ai_poll`, `ai_poll`, `update_ai_poll` | Create, refresh and partially edit a draft. |
| Poll display | `PostBody::poll_frames`, `AiPollDraft::preview_frame`, `PollFrame::event` | Use the service's voting UI and translate supported messages into application events. |
| Poll closure | `Client::finish_poll` | Submit an explicit closure request after the author confirms it. |

## Verification and limitations

The automated suite uses synthetic responses and records outbound requests. It checks routing, field encoding, errors, session changes, pagination, edit preservation and partial failure after poll upload. A separate suite uses local loopback HTTP. No automated test performs a live purchase, post, edit or deletion.

- Comment reads expose mentions, audio URLs, sticker order and permissions. Voice recording uploads are unsupported.
- Regular polls expose deadline changes. Changing an existing question or its choices has no verified endpoint.
- Ballot submission and results use the service's web UI. The host application handles presentation, source-window checks and sign-in.
- Upload stages stop on the first failure. The client never automatically resubmits a write.
- Unknown or incomplete edit blocks require an explicit replacement through the `raw` feature.
- Notification subscriptions and platform-specific FFI bindings are outside the current crate.

See the [usage guide](../README.md) and [protocol notes](protocol.md).
