use super::Recording;
use libdcinside::poll::PollReference;
use libdcinside::{
    AppIdentity, Error, MemberSession, ReadRoute,
    http::{Body, Request, Response},
    prelude::*,
};
use std::collections::BTreeMap;

fn setup(bodies: &[&'static [u8]]) -> (Client, Recording) {
    let transport = Recording::default();
    transport
        .responses
        .lock()
        .unwrap()
        .extend(bodies.iter().copied().map(Response::json));
    let client = Client::builder(transport.clone())
        .identity(AppIdentity::new("app").unwrap())
        .session(Session::Member(MemberSession::new("writer").unwrap()))
        .read_route(ReadRoute::Direct)
        .build()
        .unwrap();
    (client, transport)
}

fn fields(request: &Request) -> BTreeMap<String, String> {
    match &request.body {
        Body::Form { fields } | Body::Multipart { fields, .. } => fields.iter().cloned().collect(),
        Body::Empty => request.url.query_pairs().into_owned().collect(),
        _ => panic!("expected form or query"),
    }
}

const POST: &[u8] = include_bytes!("../fixtures/post.json");
const EDIT: &[u8] = include_bytes!("../fixtures/edit_special.json");
const COMMENTS: &[u8] = include_bytes!("../fixtures/comments.json");
const OK: &[u8] = br#"{"result":true}"#;
const WRITTEN: &[u8] = br#"{"result":true,"cause":"42"}"#;
const NEXT: &[u8] = br#"{"gall_info":[{"gall_title":"title","ser_pos":"cursor"}],"gall_list":[
    {"no":10,"subject":"a","headnum":"first"},{"no":9,"subject":"b","headnum":"last"}]}"#;

#[tokio::test]
async fn page_queries_are_lazy_and_keep_their_position_on_failure() {
    let (client, transport) = setup(&[
        NEXT,
        br#"{"result":false,"cause":"busy"}"#,
        include_bytes!("../fixtures/posts.json"),
        br#"{"gall_info":[],"gall_list":[]}"#,
    ]);
    let mut pages = client
        .gallery("test")
        .unwrap()
        .posts()
        .search_in(SearchField::Subject, "Rust & Kotlin")
        .recommended()
        .head(7)
        .pages();
    assert!(transport.requests.lock().unwrap().is_empty());
    assert_eq!(pages.next().await.unwrap().unwrap().len(), 2);
    assert!(matches!(pages.next().await, Err(Error::Api { .. })));
    assert_eq!(pages.next().await.unwrap().unwrap().len(), 1);
    assert!(pages.next().await.unwrap().is_none());
    assert!(pages.next().await.unwrap().is_none());
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 4);
    let first = fields(&requests[0]);
    assert_eq!(first["page"], "1");
    assert!(!first.contains_key("ser_pos"));
    let second = fields(&requests[1]);
    assert_eq!(second["page"], "2");
    assert_eq!(second["ser_pos"], "cursor");
    assert_eq!(second["pageLastHeadnum"], "last");
    assert_eq!(second["s_type"], "subject");
    assert_eq!(second["serVal"], "Rust & Kotlin");
    assert_eq!(second["headid"], "7");
    assert_eq!(second["recommend"], "1");
    assert_eq!(second, fields(&requests[2]));
    assert_eq!(fields(&requests[3])["page"], "3");
    assert_eq!(fields(&requests[3])["pageLastHeadnum"], "77");
}

#[tokio::test]
async fn pages_stop_on_repeated_posts_and_at_max_page_number() {
    let (client, transport) = setup(&[NEXT, NEXT, NEXT]);
    let gallery = client.gallery("test").unwrap();
    let mut pages = gallery.posts().notices().pages();
    assert!(pages.next().await.unwrap().is_some());
    assert!(pages.next().await.unwrap().is_none());
    assert!(pages.next().await.unwrap().is_none());
    let mut last = gallery.posts().page(Page::new(u32::MAX).unwrap()).pages();
    assert!(last.next().await.unwrap().is_some());
    assert!(last.next().await.unwrap().is_none());
    assert_eq!(transport.requests.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn comment_pages_start_from_the_focused_response_and_stop_at_total() {
    let (client, transport) = setup(&[
        POST,
        br#"{"total_comment":3,"total_page":3,"re_page":2,"comment_list":[{"comment_no":7}]}"#,
        br#"{"total_comment":3,"total_page":3,"re_page":3,"comment_list":[{"comment_no":8}]}"#,
    ]);
    let post = client
        .gallery("test")
        .unwrap()
        .post(PostId::new(42).unwrap())
        .await
        .unwrap();
    let mut pages = post
        .comments()
        .focus(CommentId::new(7).unwrap())
        .newest()
        .pages();
    assert_eq!(pages.next().await.unwrap().unwrap().page, 2);
    assert_eq!(pages.next().await.unwrap().unwrap().page, 3);
    assert!(pages.next().await.unwrap().is_none());
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    assert_eq!(fields(&requests[1])["comment_no"], "7");
    let next = fields(&requests[2]);
    assert!(!next.contains_key("comment_no"));
    assert_eq!(next["re_page"], "3");
    assert_eq!(next["csort"], "new");
}

#[tokio::test]
async fn comment_handles_derive_author_and_reply_context_without_extra_reads() {
    let (client, transport) = setup(&[POST, COMMENTS, OK, OK, OK, OK]);
    let gallery = client.gallery("programming").unwrap();
    let post = gallery.post(PostId::new(42).unwrap()).await.unwrap();
    let page = post.comments().send().await.unwrap();
    let comment = &page[1];
    post.comment("hello").await.unwrap();
    comment
        .reply(NewComment::text("reply").gallery_nickname(true))
        .await
        .unwrap();
    comment.edit("updated").await.unwrap();
    comment.delete().await.unwrap();
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 6);
    for request in &requests[2..] {
        let f = fields(request);
        assert_eq!(f["no"], "42");
        assert_eq!(f["board_id"], "original-author");
        assert_eq!(f["best_comid"], "best-gallery");
        assert_eq!(f["best_comno"], "99");
    }
    assert_eq!(fields(&requests[2])["comment_memo"], "hello");
    let reply = fields(&requests[3]);
    assert_eq!(reply["reple_id"], "reply-author");
    assert_eq!(reply["comment_no"], "101");
    assert_eq!(reply["use_gall_nickname"], "1");
    assert_eq!(fields(&requests[4])["mode"], "com_modify");
    assert_eq!(fields(&requests[5])["mode"], "comment_del");
}

#[tokio::test]
async fn typed_edits_preserve_the_destination_and_track_image_removal() {
    let (client, transport) = setup(&[EDIT, WRITTEN]);
    let gallery = client.gallery("programming").unwrap();
    let mut draft = gallery.edit_draft(PostId::new(42).unwrap()).await.unwrap();
    assert_eq!(draft.id().get(), 42);
    assert_eq!(draft.subject(), "특수 & 블록");
    draft.set_subject("updated");
    assert!(draft.remove_image(0).is_err());
    assert!(draft.remove(100).is_err());
    draft.remove_image(4).unwrap();
    assert!(draft.remove_image(4).is_err());
    draft.replace(0, ContentBlock::Text("body".into())).unwrap();
    assert!(
        !draft
            .blocks()
            .iter()
            .any(|b| matches!(b, ContentBlock::ExistingImage(_)))
    );
    assert!(
        client
            .gallery("other")
            .unwrap()
            .save_post(draft.clone())
            .await
            .is_err()
    );
    gallery.save_post(draft).await.unwrap();
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    let f = fields(&requests[1]);
    assert_eq!(f["mode"], "modify");
    assert_eq!(f["no"], "42");
    assert_eq!(f["subject"], "updated");
    assert_eq!(f["file_del_img[0]"], "4");
    assert_eq!(f["memo_block[7]"], "Dc_App_zzal_23");
    assert_eq!(f["vote"], "private-poll-code");
}

#[tokio::test]
async fn moving_an_image_keeps_it_and_replacing_the_last_reference_deletes_it() {
    let (client, transport) = setup(&[EDIT, WRITTEN, WRITTEN]);
    let gallery = client.gallery("programming").unwrap();
    let mut draft = gallery.edit_draft(PostId::new(42).unwrap()).await.unwrap();
    let image = draft.remove(7).unwrap();
    draft.insert(0, image).unwrap();
    gallery.save_post(draft.clone()).await.unwrap();
    draft
        .replace(0, ContentBlock::Text("replaced".into()))
        .unwrap();
    gallery.save_post(draft.clone()).await.unwrap();
    draft.push(ContentBlock::ExistingImage(2));
    assert!(gallery.save_post(draft).await.is_err());
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    let moved = fields(&requests[1]);
    assert_eq!(moved["memo_block[0]"], "Dc_App_Img_4");
    assert!(!moved.contains_key("file_del_img[0]"));
    assert_eq!(fields(&requests[2])["file_del_img[0]"], "4");
}

#[tokio::test]
async fn typed_poll_creation_and_publishing_are_separate_explicit_writes() {
    let (client, transport) = setup(&[br#"{"result":true,"cause":"poll-id"}"#, WRITTEN, OK]);
    let gallery = client.gallery("programming").unwrap();
    let image = MediaFile::new("test.png", "image/png", b"png".as_slice());
    let poll = Poll::new("choose")
        .choice("one")
        .choice(PollChoice::text("two").with_image(image))
        .multiple(2)
        .permission(PollPermission::FixedNickname)
        .deadline(PollDeadline::new(2028, 2, 29, 1, 5).unwrap())
        .preview_results(true);
    let reference = gallery.create_poll(poll).await.unwrap();
    let id = gallery
        .create_post("title")
        .text("body")
        .poll(&reference)
        .send()
        .await
        .unwrap()
        .id;
    gallery
        .set_poll_deadline(id, &reference, None)
        .await
        .unwrap();
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    let f = fields(&requests[0]);
    assert_eq!(f["permission"], "M");
    assert_eq!(f["multi_cnt"], "2");
    assert_eq!(f["end_date"], "2028-02-29 01:05");
    assert!(
        matches!(&requests[0].body, Body::Multipart {files,..} if files[0].field == "vote_img[1]")
    );
    assert_eq!(fields(&requests[1])["vote"], "poll-id");
    assert_eq!(fields(&requests[2])["end_date_set"], "0");
}

#[tokio::test]
async fn ai_poll_edit_distinguishes_omitted_one_day_and_maximum() {
    let (client, transport) = setup(&[br#"{"key":"key"}"#, OK, OK, OK]);
    let gallery = client.gallery("programming").unwrap();
    let poll = AiPoll::new("subject", "body")
        .permission(PollPermission::GalleryMember)
        .deadline(PollDeadline::new(2028, 2, 29, 1, 5).unwrap());
    let reference = gallery
        .create_ai_poll(poll)
        .await
        .unwrap()
        .attachment()
        .unwrap();
    assert!(
        gallery
            .update_ai_poll(&reference, AiPollEdit::new())
            .await
            .is_err()
    );
    gallery
        .update_ai_poll(&reference, AiPollEdit::new().title("q"))
        .await
        .unwrap();
    gallery
        .update_ai_poll(&reference, AiPollEdit::new().deadline(AiDeadline::OneDay))
        .await
        .unwrap();
    gallery
        .update_ai_poll(&reference, AiPollEdit::new().deadline(AiDeadline::Maximum))
        .await
        .unwrap();
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 4);
    assert_eq!(fields(&requests[0])["permission"], "member");
    assert_eq!(fields(&requests[0])["ends_at"], "202802290105");
    assert!(!fields(&requests[1]).contains_key("ends_at"));
    assert_eq!(fields(&requests[2])["ends_at"], "");
    assert_eq!(fields(&requests[3])["ends_at"], "max");
}

#[tokio::test]
async fn invalid_targets_and_drafts_do_not_send_writes() {
    let (client, transport) = setup(&[EDIT]);
    assert!(client.gallery("../bad").is_err());
    let gallery = client.gallery("programming").unwrap();
    assert!(gallery.posts().search(" ").send().await.is_err());
    assert!(gallery.create_post("empty").send().await.is_err());
    assert!(
        gallery
            .create_poll(Poll::new("test").choices(["a", "b"]).multiple(1))
            .await
            .is_err()
    );
    assert!(gallery.edit_draft(PostId::new(43).unwrap()).await.is_err());
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn global_search_supports_explicit_pages() {
    let (client, transport) = setup(&[br#"{"board":[]}"#, br#"{"gall_list":[]}"#]);
    client
        .search("Rust")
        .page(Page::new(2).unwrap())
        .send()
        .await
        .unwrap();
    client
        .search_galleries("Rust")
        .page(Page::new(3).unwrap())
        .send()
        .await
        .unwrap();
    let requests = transport.requests.lock().unwrap();
    assert_eq!(fields(&requests[0])["page"], "2");
    assert_eq!(fields(&requests[1])["page"], "3");
}

#[tokio::test]
async fn general_settings_do_not_change_secret_posts_to_public() {
    let (client, transport) = setup(&[WRITTEN, WRITTEN, WRITTEN]);
    let gallery = client.gallery("test").unwrap();
    let draft = || gallery.create_post("title").text("body");
    draft()
        .secret("pw")
        .disallow_repost(true)
        .send()
        .await
        .unwrap();
    draft()
        .disallow_repost(true)
        .secret("pw")
        .send()
        .await
        .unwrap();
    draft().secret("pw").public().send().await.unwrap();
    assert!(matches!(
        draft().secret("").quick(true).send().await,
        Err(Error::InvalidInput {
            field: "secret post",
            ..
        })
    ));

    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    let first = fields(&requests[0]);
    assert_eq!(first, fields(&requests[1]));
    assert_eq!(first["secret_use"], "1");
    assert_eq!(first["secret_password"], "pw");
    assert_eq!(first["not_allowed_pum"], "1");
    let public = fields(&requests[2]);
    assert_eq!(public["secret_use"], "0");
    assert!(!public.contains_key("secret_password"));
}

#[tokio::test]
async fn handles_keep_equal_post_numbers_in_separate_galleries() {
    let (client, transport) = setup(&[POST, POST, COMMENTS, OK, OK, WRITTEN, WRITTEN]);
    let id = PostId::new(42).unwrap();
    let first = client.gallery("one").unwrap().post(id).await.unwrap();
    let second = client.gallery("two").unwrap().post(id).await.unwrap();
    assert_eq!(first.gallery_id().as_str(), "one");
    let comments = first.comments().send().await.unwrap();
    second.comment("two").await.unwrap();
    comments[0].reply("one").await.unwrap();
    assert_eq!(first.upvote().await.unwrap().count(), Some(42));
    second.downvote().await.unwrap();

    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 7);
    for (request, gallery) in requests
        .iter()
        .zip(["one", "two", "one", "two", "one", "one", "two"])
    {
        let params = fields(request);
        assert_eq!(params["id"], gallery);
        assert_eq!(params["no"], "42");
    }
    assert_eq!(requests[5].url.path(), "/api/_recommend_up.php");
    assert_eq!(requests[6].url.path(), "/api/_recommend_down.php");
}

#[tokio::test]
async fn mismatched_responses_cannot_become_post_handles() {
    const NAMED: &[u8] =
        br#"{"view_info":{"no":42,"subject":"x","gall_id":"one"},"view_main":{"memo":"post"}}"#;
    let (client, transport) = setup(&[POST, NAMED, NAMED]);
    let gallery = client.gallery("two").unwrap();
    assert!(matches!(
        gallery.post(PostId::new(13).unwrap()).await,
        Err(Error::Protocol(_))
    ));
    let id = PostId::new(42).unwrap();
    assert!(matches!(gallery.post(id).await, Err(Error::Protocol(_))));
    let mini = client.gallery("mi$one").unwrap().post(id).await.unwrap();
    assert_eq!(mini.gallery_id().as_str(), "mi$one");
    assert_eq!(transport.requests.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn typed_comment_content_preserves_color_and_display_order() {
    let (client, transport) = setup(&[
        POST,
        br#"{"result":true,"img_tag":"<img a>"}"#,
        br#"{"result":true,"img_tag":"<img b>"}"#,
        OK,
        OK,
        OK,
        OK,
        OK,
        OK,
    ]);
    let post = client
        .gallery("test")
        .unwrap()
        .post(PostId::new(42).unwrap())
        .await
        .unwrap();
    let a = client.insert_dccon(7, 22).await.unwrap();
    let b = client.insert_dccon(7, 23).await.unwrap();
    let text = TextCon::new("first");
    let other = TextCon::new("second")
        .background(Color::rgb(0, 15, 234))
        .foreground(Color::WHITE);
    post.comment(text.clone()).await.unwrap();
    post.comment((text.clone(), other)).await.unwrap();
    post.comment((a.clone(), text.clone())).await.unwrap();
    post.comment((text, a.clone())).await.unwrap();
    post.comment(a.clone()).await.unwrap();
    post.comment((b, a)).await.unwrap();
    assert!(
        post.comment((TextCon::new("first"), TextCon::new("")))
            .await
            .is_err()
    );

    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 9);
    let single = fields(&requests[3]);
    assert_eq!(single["comment_memo"], "first");
    assert_eq!(single["txtcon_bcolor"], "#FFFFFF");
    assert_eq!(single["txtcon_fcolor"], "#000000");
    assert!(!single.contains_key("txtcon2_memo"));
    let pair = fields(&requests[4]);
    assert_eq!(pair["txtcon2_memo"], "second");
    assert_eq!(pair["txtcon2_bcolor"], "#000FEA");
    assert_eq!(pair["txtcon2_fcolor"], "#FFFFFF");
    for (request, left) in requests[5..7].iter().zip(["1", "0"]) {
        let mixed = fields(request);
        assert_eq!(mixed["txtcon_dccon_left"], left);
        assert_eq!(mixed["txtcon_dccon_idx"], "22");
        assert_eq!(mixed["txtcon_dccon"], "<img a>");
    }
    assert_eq!(fields(&requests[7])["detail_idx"], "22");
    let tags = fields(&requests[8]);
    assert_eq!(tags["detail_idx[0]"], "23");
    assert_eq!(tags["detail_idx[1]"], "22");
    assert_eq!(tags["comment_memo"], "<img b><img a>");
}

const POLL: &[u8] = br#"{"result":true,"cause":"poll-id"}"#;
const REJECTED: &[u8] = br#"{"result":false,"cause":"busy"}"#;

fn poll() -> Poll {
    Poll::new("choose").choice("one").choice("two").multiple(2)
}

#[tokio::test]
async fn inline_poll_is_lazy_and_keeps_its_position() {
    let (client, transport) = setup(&[POLL, WRITTEN, POLL, WRITTEN]);
    let gallery = client.gallery("test").unwrap();
    let image = MediaFile::new("test.png", "image/png", b"png".as_slice());
    let draft = gallery
        .create_post("title")
        .text("before")
        .poll(poll())
        .image(image);
    assert!(transport.requests.lock().unwrap().is_empty());
    draft.send().await.unwrap();
    gallery
        .create_post("only poll")
        .poll(poll())
        .send()
        .await
        .unwrap();
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[0].url.path(), "/_app_vote_upload.php");
    assert_eq!(fields(&requests[0])["voteItem[1]"], "two");
    assert_eq!(requests[1].url.path(), "/_app_write_api.php");
    let write = fields(&requests[1]);
    assert_eq!(write["vote"], "poll-id");
    assert_eq!(write["memo_block[1]"], "Dc_App_Vote");
    assert_eq!(write["memo_block[2]"], "Dc_App_Img_0");
    assert_eq!(fields(&requests[3])["memo_block[0]"], "Dc_App_Vote");
}

#[tokio::test]
async fn invalid_drafts_never_create_orphan_polls() {
    let (client, transport) = setup(&[]);
    let gallery = client.gallery("test").unwrap();
    let image = MediaFile::new("test.mp4", "video/mp4", b"mp4".as_slice());
    for draft in [
        gallery.create_post(" ").poll(poll()),
        gallery.create_post("a").poll(poll()).image(image),
        gallery.create_post("b").poll(poll()).secret(""),
        gallery.create_post("c").poll(poll()).poll(poll()),
        gallery.create_post("d").poll(Poll::new("missing choices")),
        gallery
            .create_post("e")
            .poll(poll())
            .block(ContentBlock::Poll(PollReference::new("existing").unwrap())),
    ] {
        assert!(matches!(
            draft.send().await,
            Err(Error::InvalidInput { .. })
        ));
    }
    let anonymous = Client::builder(transport.clone())
        .identity(AppIdentity::new("app").unwrap())
        .build()
        .unwrap();
    assert!(matches!(
        anonymous
            .gallery("test")
            .unwrap()
            .create_post("title")
            .poll(poll())
            .send()
            .await,
        Err(Error::WriterRequired)
    ));
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn failed_upload_stops_before_submitting_the_post() {
    let (client, transport) = setup(&[REJECTED]);
    let result = client
        .gallery("test")
        .unwrap()
        .create_post("title")
        .poll(poll())
        .send()
        .await;
    assert!(matches!(result, Err(Error::Api { .. })));
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn failed_post_after_upload_returns_the_poll_for_explicit_reuse() {
    let (client, transport) = setup(&[POLL, REJECTED, WRITTEN]);
    let gallery = client.gallery("test").unwrap();
    let error = gallery
        .create_post("title")
        .poll(poll())
        .send()
        .await
        .unwrap_err();
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
    assert!(!format!("{error:?}").contains("poll-id"));
    let Error::PostAfterPoll { poll, source } = error else {
        panic!("expected partial failure")
    };
    assert!(matches!(*source, Error::Api { .. }));
    gallery
        .create_post("title")
        .poll(*poll)
        .send()
        .await
        .unwrap();
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    assert_eq!(fields(&requests[1]), fields(&requests[2]));
}

#[tokio::test]
async fn replies_keep_their_target_after_dropping_the_post_and_page() {
    let (client, transport) = setup(&[POST, COMMENTS, OK]);
    let id = PostId::new(42).unwrap();
    let comment = client
        .gallery("test")
        .unwrap()
        .post(id)
        .await
        .unwrap()
        .comments()
        .send()
        .await
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(comment.post_id(), id);
    assert_eq!(comment.gallery_id().as_str(), "test");
    comment.reply(TextCon::new("ok")).await.unwrap();
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    let reply = fields(&requests[2]);
    assert_eq!(reply["comment_no"], "100");
    assert_eq!(reply["board_id"], "original-author");
    assert_eq!(reply["mode"], "com_reple");
}

#[tokio::test]
async fn inserted_dccon_tags_can_be_reused_for_large_comments_and_post_blocks() {
    let (client, transport) = setup(&[
        POST,
        br#"{"result":true,"img_tag":"<img a>"}"#,
        br#"{"result":true,"img_tag":"<img b>"}"#,
        OK,
        OK,
        WRITTEN,
    ]);
    let gallery = client.gallery("test").unwrap();
    let post = gallery.post(PostId::new(42).unwrap()).await.unwrap();
    let left = client.insert_dccon(7, 22).await.unwrap();
    let right = client.insert_dccon(7, 23).await.unwrap();
    post.comment(NewComment::big_dccon(left.clone()))
        .await
        .unwrap();
    post.comment(NewComment::big_dccon_pair(left.clone(), right.clone()))
        .await
        .unwrap();
    gallery
        .create_post("title")
        .block(right.clone())
        .block((left, right))
        .send()
        .await
        .unwrap();

    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 6);
    assert_eq!(fields(&requests[3])["use_bigdccon"], "1");
    assert_eq!(fields(&requests[4])["use_bigdccon"], "1");
    assert_eq!(fields(&requests[4])["comment_memo"], "<img a><img b>");
    let fields = fields(&requests[5]);
    assert_eq!(fields["detail_idx[0]"], "23");
    assert_eq!(fields["detail_idx[1]"], "22|dccon|23");
}

#[tokio::test]
async fn each_post_setting_changes_just_its_own_field() {
    let (client, transport) = setup(&[WRITTEN]);
    client
        .gallery("one")
        .unwrap()
        .create_post("title")
        .text("body")
        .fixed(true)
        .disallow_repost(true)
        .quick(true)
        .secret("pw")
        .exclude_from_realtime_best(true)
        .gallery_nickname(true)
        .quick(false)
        .send()
        .await
        .unwrap();
    let requests = transport.requests.lock().unwrap();
    let form = fields(&requests[0]);
    for field in [
        "use_gall_nickname",
        "not_allowed_pum",
        "realtime_best_exclusion_requested",
        "secret_use",
    ] {
        assert_eq!(form[field], "1");
    }
    assert_eq!(form["is_quick"], "0");
    assert_eq!(form["fix"], "true");
    assert_eq!(form["secret_password"], "pw");
}

#[tokio::test]
async fn handles_own_their_transport_even_after_the_client_is_dropped() {
    fn assert_owned<T: Send + Sync + 'static>() {}
    assert_owned::<Client>();
    assert_owned::<GalleryClient>();
    assert_owned::<PostHandle>();
    assert_owned::<CommentHandle>();
    assert_owned::<NewPost>();
    let (client, transport) = setup(&[POST, COMMENTS, OK]);
    let gallery = client.gallery("test").unwrap();
    drop(client);
    let post = gallery.post(PostId::new(42).unwrap()).await.unwrap();
    drop(gallery);
    let comments = post.comments().newest();
    drop(post);
    let comment = comments.send().await.unwrap()[0].clone();
    comment.reply("hello").await.unwrap();
    assert_eq!(transport.requests.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn old_handles_cannot_send_as_a_previous_or_replacement_account() {
    let (mut client, transport) = setup(&[POST, COMMENTS, NEXT]);
    let independent = client.clone();
    let gallery = client.gallery("test").unwrap();
    let post = gallery.post(PostId::new(42).unwrap()).await.unwrap();
    let comments = post.comments().send().await.unwrap();
    let draft = gallery.create_post("title").poll(poll());
    let query = client.search("rust");
    let mut pages = gallery.posts().pages();
    client.clear_session();
    client.set_session(Session::Member(MemberSession::new("new").unwrap()));
    assert!(matches!(query.send().await, Err(Error::StaleHandle)));
    assert!(matches!(draft.send().await, Err(Error::StaleHandle)));
    assert!(matches!(
        gallery.clone().info().await,
        Err(Error::StaleHandle)
    ));
    assert!(matches!(pages.next().await, Err(Error::StaleHandle)));
    assert!(matches!(
        post.clone().comment("stale").await,
        Err(Error::StaleHandle)
    ));
    assert!(matches!(
        comments[0].reply("stale").await,
        Err(Error::StaleHandle)
    ));
    assert!(matches!(post.report_link(), Err(Error::StaleHandle)));
    let current = client.gallery("test").unwrap();
    client.set_identity(AppIdentity::new("other").unwrap());
    assert!(matches!(
        current.posts().send().await,
        Err(Error::StaleHandle)
    ));
    independent
        .gallery("test")
        .unwrap()
        .posts()
        .send()
        .await
        .unwrap();
    assert_eq!(transport.requests.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn search_queries_are_lazy_and_retry_the_failed_page() {
    const A: &[u8] = br#"{"board":[{"id":"a","no":1,"title":"first"}]}"#;
    const B: &[u8] = br#"{"board":[{"id":"b","no":1,"title":"second"}]}"#;
    const G: &[u8] = br#"{"main_gall":[{"id":"example"}]}"#;
    let (client, transport) = setup(&[A, REJECTED, B, B, G, G]);
    let mut posts = client.search("Rust").pages();
    let mut galleries = client
        .search_galleries("rust")
        .page(Page::new(4).unwrap())
        .pages();
    assert!(client.search(" ").send().await.is_err());
    assert!(client.search_galleries("").send().await.is_err());
    assert!(transport.requests.lock().unwrap().is_empty());
    assert_eq!(
        posts.next().await.unwrap().unwrap().posts()[0].title,
        "first"
    );
    assert!(matches!(posts.next().await, Err(Error::Api { .. })));
    assert_eq!(
        posts.next().await.unwrap().unwrap().posts()[0].title,
        "second"
    );
    assert!(posts.next().await.unwrap().is_none());
    assert!(posts.next().await.unwrap().is_none());
    assert_eq!(
        galleries.next().await.unwrap().unwrap().galleries().count(),
        1
    );
    assert!(galleries.next().await.unwrap().is_none());
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 6);
    assert!(!fields(&requests[0]).contains_key("page"));
    for (req, page) in requests[1..].iter().zip(["2", "2", "3", "4", "5"]) {
        assert_eq!(fields(req)["page"], page);
    }
    assert_eq!(fields(&requests[0])["search_type"], "search_main");
    assert_eq!(fields(&requests[4])["search_type"], "gall_name");
}

#[tokio::test]
async fn an_edit_loaded_before_logout_cannot_be_submitted_from_a_new_handle() {
    let (mut client, transport) = setup(&[EDIT]);
    let original = client.gallery("programming").unwrap();
    let mut edit = original.edit_draft(PostId::new(42).unwrap()).await.unwrap();
    edit.set_subject("Pending edit");
    client.clear_session();
    client.set_session(Session::Member(MemberSession::new("another").unwrap()));
    let reopened = client.gallery("programming").unwrap();
    assert!(matches!(
        reopened.save_post(edit).await,
        Err(Error::StaleHandle)
    ));
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn failed_sign_in_keeps_existing_handles_usable() {
    let (mut client, transport) = setup(&[REJECTED, NEXT]);
    let gallery = client.gallery("test").unwrap();
    assert!(client.login("member", "invalid").await.is_err());
    assert_eq!(gallery.posts().send().await.unwrap().len(), 2);
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}
