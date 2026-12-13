#![cfg(not(target_arch = "wasm32"))]

use libdcinside::{
    AppIdentity, Client, CommentId, Context, Endpoints, Error, GalleryId, Guest, MemberSession,
    PostId, Result, Session,
    http::{Body, Method, Request, Response, Transport},
    model::*,
    protocol::*,
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};

fn gallery() -> GalleryId {
    "programming".parse().unwrap()
}
fn post() -> PostId {
    PostId::new(42).unwrap()
}
fn comment() -> CommentId {
    CommentId::new(15).unwrap()
}
fn context() -> Context {
    Context {
        identity: Some(
            AppIdentity::new("app-id")
                .unwrap()
                .with_client_token("client-token"),
        ),
        session: Session::Member(MemberSession::new("member-id").unwrap()),
        ..Default::default()
    }
}
fn fields(request: &Request) -> BTreeMap<&str, &str> {
    match &request.body {
        Body::Multipart { fields, .. } | Body::Form { fields } => fields
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect(),
        _ => panic!("expected form"),
    }
}
fn edit_info() -> EditPostInfo {
    decode(include_bytes!("fixtures/edit_post.json")).unwrap()
}
fn file() -> MediaFile {
    MediaFile::new(
        "movie.mp4",
        "video/mp4",
        bytes::Bytes::from_static(b"movie bytes"),
    )
}

#[test]
fn comment_edit_uses_modify_endpoint_and_existing_comment_id() {
    let request = ReadEditComment {
        gallery: gallery(),
        post: post(),
        comment: comment(),
    }
    .request(&context())
    .unwrap();
    assert_eq!(request.url.path(), "/api/comment_modify");
    let f = fields(&request);
    assert_eq!(f["comment_no"], "15");
    assert_eq!(f["no"], "42");
    assert_eq!(f["user_id"], "member-id");
    let edit = EditComment {
        gallery: gallery(),
        post: post(),
        comment: comment(),
        context: CommentContext {
            board_id: "post-author".into(),
            best_comment_no: 99,
            ..Default::default()
        },
        content: CommentContent::Text("수정 & +".into()),
        captcha: Some("code".into()),
        random_code: Some("random".into()),
    };
    let request = edit.request(&context()).unwrap();
    let f = fields(&request);
    assert_eq!(request.url.path(), "/api/comment_ok.php");
    assert_eq!(f["mode"], "com_modify");
    assert_eq!(f["comment_no"], "15");
    assert_eq!(f["comment_memo"], "수정 & +");
    assert_eq!(f["board_id"], "post-author");
    assert_eq!(f["best_comno"], "99");
    assert_eq!(f["captcha_code"], "code");
    assert_eq!(f["rand_code"], "random");
    assert!(!f.contains_key("reple_id"));
    let Body::Form { fields } = request.body else {
        panic!("comment edits use a URL-encoded form")
    };
    assert_eq!(
        fields.iter().filter(|(key, _)| key == "comment_no").count(),
        1
    );
}

#[test]
fn comment_edit_info_and_write_result_preserve_remaining_edits() {
    let read: CommentEditInfo = ReadEditComment {
        gallery: gallery(),
        post: post(),
        comment: comment(),
    }
    .decode(br#"{"result":true,"memo":"old &amp; text","modify_remain":"2"}"#)
    .unwrap();
    assert_eq!(read.text, "old &amp; text");
    assert_eq!(read.modify_remain, Some(2));
    let result: CommentWriteResult =
        decode(br#"[{"result":true,"data":"15","modify_remain":1}]"#).unwrap();
    assert_eq!(result.comment_id(), Some(comment()));
    assert_eq!(result.modify_remain, Some(1));
    assert!(
        ReadEditComment {
            gallery: gallery(),
            post: post(),
            comment: comment()
        }
        .request(&Context::default())
        .is_err()
    );
}

#[test]
fn edit_snapshot_preserves_flags_head_and_existing_image_slots() {
    let mut draft = edit_info().into_draft().unwrap();
    assert_eq!(draft.subject, "old & title");
    assert!(matches!(&draft.content[0], ContentBlock::Html(html) if html == "<div>old text</div>"));
    assert!(matches!(draft.content[1], ContentBlock::ExistingImage(0)));
    draft.subject = "new title".into();
    draft.content.push(ContentBlock::Image(MediaFile::new(
        "new.png",
        "image/png",
        bytes::Bytes::from_static(b"new image"),
    )));
    let request = WritePost {
        gallery: gallery(),
        draft,
        edit: Some(post()),
    }
    .request(&context())
    .unwrap();
    let f = fields(&request);
    assert_eq!(f["mode"], "modify");
    assert_eq!(f["fix"], "true");
    assert_eq!(f["secret_use"], "1");
    assert!(!f.contains_key("secret_password"));
    assert_eq!(f["head_no"], "3");
    assert_eq!(f["memo_block[1]"], "Dc_App_Img_0");
    assert_eq!(f["memo_block[2]"], "Dc_App_Img_1");
    if let Body::Multipart { files, .. } = request.body {
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].field, "upload[1]");
    }
}

#[test]
fn unsafe_edit_drafts_and_snapshot_reuse_are_rejected() {
    assert!(
        WritePost {
            gallery: gallery(),
            draft: PostDraft::text("title", "body"),
            edit: Some(post())
        }
        .request(&context())
        .is_err()
    );
    assert!(
        WritePost {
            gallery: gallery(),
            draft: edit_info().into_draft().unwrap(),
            edit: Some(PostId::new(99).unwrap())
        }
        .request(&context())
        .is_err()
    );
    assert!(
        WritePost {
            gallery: gallery(),
            draft: edit_info().into_draft().unwrap(),
            edit: None
        }
        .request(&context())
        .is_err()
    );
    let mut info = edit_info();
    info.memo[1].insert("tag_value".into(), "unknown_special_block".into());
    assert!(info.into_draft().is_err());
}

#[test]
fn deleting_an_existing_image_requires_removing_its_block() {
    let mut draft = edit_info().into_draft().unwrap();
    draft.edit_state.as_mut().unwrap().deleted_images = vec![0, 0];
    assert!(
        WritePost {
            gallery: gallery(),
            draft: draft.clone(),
            edit: Some(post())
        }
        .request(&context())
        .is_err()
    );
    draft
        .content
        .retain(|content| !matches!(content, ContentBlock::ExistingImage(0)));
    let request = WritePost {
        gallery: gallery(),
        draft,
        edit: Some(post()),
    }
    .request(&context())
    .unwrap();
    let f = fields(&request);
    assert_eq!(f["file_del_img[0]"], "0");
    assert!(!f.contains_key("file_del_img[1]"));
}

#[test]
fn new_secret_posts_require_a_password_and_encode_it_as_a_separate_field() {
    let mut draft = PostDraft::text("secret", "body");
    draft.settings.privacy = Some(PostPrivacy::Secret(None));
    assert!(
        WritePost {
            gallery: gallery(),
            draft: draft.clone(),
            edit: None
        }
        .request(&context())
        .is_err()
    );
    draft.settings.privacy = Some(PostPrivacy::Secret(Some("new-password".into())));
    let request = WritePost {
        gallery: gallery(),
        draft,
        edit: None,
    }
    .request(&context())
    .unwrap();
    assert_eq!(fields(&request)["secret_password"], "new-password");
    assert_eq!(fields(&request)["secret_use"], "1");
}

#[test]
fn typed_post_results_require_an_identifier_on_creation_and_keep_it_on_edit() {
    let write = WritePost {
        gallery: gallery(),
        draft: PostDraft::text("title", "body"),
        edit: None,
    };
    assert_eq!(
        write
            .decode(br#"[{"result":true,"cause":"42","id":"programming"}]"#)
            .unwrap()
            .id,
        post()
    );
    assert!(write.decode(br#"{"result":true,"cause":"ok"}"#).is_err());
    let edit = WritePost {
        edit: Some(post()),
        ..write
    };
    assert_eq!(
        edit.decode(br#"{"result":true,"cause":"ok"}"#).unwrap().id,
        post()
    );
}

#[test]
fn search_handles_both_old_and_new_keys_and_rejects_unrecognized_objects() {
    let endpoint = Search {
        keyword: "query".into(),
        page: None,
    };
    let result = endpoint.decode(br#"{"board":[],"list":[{"id":"programming","no":"42","title":"fallback"}],"wiki":[{"title":"wiki","url":"https://example.invalid/"}],"realtime":[]}"#).unwrap();
    assert_eq!(result.posts()[0].id, post());
    assert_eq!(result.wiki[0].title, "wiki");
    let result = endpoint.decode(br#"{"board":[{"id":"programming","no":42,"title":"preferred"}],"list":[{"id":"programming","no":43,"title":"other"}]}"#).unwrap();
    assert_eq!(result.posts()[0].title, "preferred");
    assert!(endpoint.decode(b"{}").is_err());
    assert!(
        SearchGalleries {
            keyword: "q".into(),
            page: None
        }
        .decode(b"{}")
        .is_err()
    );
    let gallery_result = SearchGalleries { keyword: "q".into(), page: None }.decode(br#"{"gall_list":[{"id":"programming","title":"one"}],"main_gall":[{"id":"programming","title":"duplicate"}]}"#).unwrap();
    assert_eq!(gallery_result.galleries().count(), 1);
}

#[test]
fn home_preserves_legacy_and_current_sections_with_explicit_fallbacks() {
    let home = ReadHome.decode(br#"[{"hit":[],"best":[],"bestfix":[{"id":"programming","no":"42","title":"best"}],"issuezoom":[],"livebest":[{"id":"programming","no":43,"title":"live"}],"new_gallery":[{"id":"new_gallery","title":"new"}]}]"#).unwrap();
    assert_eq!(home.best_posts()[0].id, post());
    assert_eq!(home.issue_posts()[0].title, "live");
    assert_eq!(home.new_gallery.len(), 1);
    assert!(ReadHome.decode(b"{}").is_err());
    let request = ReadHome.request(&Context::default()).unwrap();
    assert_eq!(
        request.url.as_str(),
        "https://json2.dcinside.com/json3/main_content_new.php"
    );
}

#[test]
fn all_membership_requests_use_member_identity_and_correct_modes() {
    let cx = context();
    let requests = [
        ReadManagedGalleries.request(&cx).unwrap(),
        ReadJoinedMiniGalleries.request(&cx).unwrap(),
        ReadJoinQuestion { gallery: gallery() }
            .request(&cx)
            .unwrap(),
        JoinMiniGallery {
            gallery: gallery(),
            answer: Some("answer".into()),
        }
        .request(&cx)
        .unwrap(),
        LeaveMiniGallery { gallery: gallery() }
            .request(&cx)
            .unwrap(),
    ];
    let paths = [
        "/api/mymanageGallChk",
        "/api/myminijoinGallChk",
        "/api/memberjoin",
        "/api/memberjoin_ok",
        "/api/memberout_ok",
    ];
    for (request, path) in requests.iter().zip(paths) {
        assert_eq!(request.url.path(), path);
        assert_eq!(fields(request)["user_id"], "member-id");
        assert_eq!(fields(request)["app_id"], "app-id");
    }
    assert_eq!(fields(&requests[3])["question_memo"], "answer");
    assert!(ReadManagedGalleries.request(&Context::default()).is_err());
    assert!(
        JoinMiniGallery {
            gallery: gallery(),
            answer: None
        }
        .request(&Context::default())
        .is_err()
    );
    let managed = ReadManagedGalleries.decode(br#"[{"mymanageList":[{"gall_id":"programming","gall_koname":"test","gall_hide":"0","gall_type":"M","manager_type":"S"}]}]"#).unwrap();
    assert_eq!(managed.galleries[0].id, gallery());
    let joined = ReadJoinedMiniGalleries.decode(br#"[{"myjoinmini_in":[{"id":"programming","title":"test","gall_hide":"1"}],"myjoinmini_hold":null,"myjoinmini_out":[]} ]"#).unwrap();
    assert_eq!(joined.joined[0].visibility, 1);
    assert!(joined.pending.is_empty());
}

#[test]
fn management_modes_preserve_the_server_response_state() {
    for (action, mode) in [
        (PostManagement::HeadText(3), "headtext"),
        (PostManagement::ToggleNotice, "notify"),
        (PostManagement::ToggleRecommended, "recommend"),
    ] {
        let endpoint = ManagePost {
            gallery: gallery(),
            post: post(),
            action,
        };
        let request = endpoint.request(&context()).unwrap();
        let f = fields(&request);
        assert_eq!(request.url.path(), "/api/_manager_request.php");
        assert_eq!(f["mode"], mode);
        assert_eq!(f["user_id"], "member-id");
        if mode == "headtext" {
            assert_eq!(f["headtxt_no"], "3");
        }
        let result = endpoint
            .decode(br#"[{"result":true,"cause":"ok","state":"off"}]"#)
            .unwrap();
        assert_eq!(result.state.as_deref(), Some("off"));
        assert!(endpoint.request(&Context::default()).is_err());
    }
}

#[test]
fn user_block_uses_form_body_and_retains_comment_context() {
    let request = BlockUser {
        gallery: gallery(),
        post: post(),
        options: BlockOptions {
            comment: Some(comment()),
            hours: 24,
            memo: "사유 & +".into(),
            csrf_token: Some("web-token".into()),
            ..Default::default()
        },
    }
    .request(&context())
    .unwrap();
    assert!(matches!(request.body, Body::Form { .. }));
    assert_eq!(
        request.url.as_str(),
        "https://m.dcinside.com/api/minor_avoid"
    );
    let f = fields(&request);
    assert_eq!(f["confirm_id"], "member-id");
    assert_eq!(f["comment_no"], "15");
    assert_eq!(f["avoid_memo"], "사유 & +");
    assert_eq!(f["_token"], "web-token");
    assert_eq!(f["avoid_category"], "7");
    assert!(
        BlockUser {
            gallery: gallery(),
            post: post(),
            options: BlockOptions {
                hours: 0,
                ..Default::default()
            }
        }
        .request(&context())
        .is_err()
    );
}

#[test]
fn restriction_deadlines_validate_dates_and_serialize_korean_local_time() {
    assert!(RestrictionDeadline::new(2025, 2, 29, 0, 0).is_err());
    assert!(RestrictionDeadline::new(2026, 13, 1, 0, 0).is_err());
    assert!(RestrictionDeadline::new(2026, 12, 11, 24, 0).is_err());
    assert!(RestrictionDeadline::new(2024, 2, 29, 0, 0).is_ok());
    let deadline = RestrictionDeadline::new(2026, 12, 11, 14, 30).unwrap();
    let request = RestrictGuests {
        gallery: gallery(),
        restrictions: GuestRestrictions {
            proxy_until: Some(deadline.clone()),
            image: Some((deadline, ImageRestrictionTarget::ProxyAndCellular)),
            ..Default::default()
        },
    }
    .request(&context())
    .unwrap();
    let f = fields(&request);
    assert_eq!(f["proxyDate"], "2026.12.11 14:30");
    assert_eq!(f["imgStatus"], "P,M");
    assert!(!f.contains_key("mobileDate"));
    assert_eq!(request.url.path(), "/management/minor/nomember/programming");
}

#[test]
fn report_and_management_links_use_the_correct_hosts_and_identity_fields() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let cx = context();
    let report = post_report_link(&cx, &gallery(), post()).unwrap();
    assert_eq!(report.host_str(), Some("m.dcinside.com"));
    let hash = report
        .query_pairs()
        .find(|(key, _)| key == "hash")
        .unwrap()
        .1
        .into_owned();
    let target =
        libdcinside::Url::parse(&String::from_utf8(STANDARD.decode(hash).unwrap()).unwrap())
            .unwrap();
    assert_eq!(target.path(), "/api/report.php");
    let q: BTreeMap<_, _> = target
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    assert_eq!(q["report_new"], "1");
    assert_eq!(q["confirm_id"], "member-id");
    assert_eq!(
        management_link(&cx, &gallery()).unwrap().path(),
        "/management/minor/main/programming"
    );
    let block = block_user_link(&cx, &gallery(), post(), Some(comment())).unwrap();
    assert!(
        block
            .query_pairs()
            .any(|(key, value)| key == "comment_no" && value == "15")
    );
    assert!(management_link(&Context::default(), &gallery()).is_err());
    let request = RecommendHit {
        gallery: gallery(),
        post: post(),
    }
    .request(&cx)
    .unwrap();
    assert_eq!(request.url.path(), "/api/hit_recommend");
    assert_eq!(fields(&request)["confirm_id"], "member-id");
}

#[test]
fn movie_upload_register_and_post_blocks_follow_the_three_protocols() {
    let cx = context();
    let check = CheckMovieUpload { gallery: gallery() }
        .request(&cx)
        .unwrap();
    assert_eq!(check.method, Method::Get);
    assert!(
        check
            .url
            .query_pairs()
            .any(|(k, v)| k == "mode" && v == "movie")
    );
    let upload = UploadMovie {
        gallery: gallery(),
        file: file(),
    };
    let request = upload.request(&cx).unwrap();
    assert_eq!(
        request.url.as_str(),
        "https://m4up4.dcinside.com/movie_upload_v1.php"
    );
    assert_eq!(fields(&request)["thum_count"], "1");
    if let Body::Multipart { files, .. } = request.body {
        assert_eq!(files[0].field, "avatar");
    }
    let movie = upload.decode(br#"{"file_no":"77","thum_url_arr":["https://example.invalid/thumb.jpg"],"width":"640","height":480}"#).unwrap();
    let register = RegisterMovieInfo {
        gallery: gallery(),
        movie,
        options: MovieOptions {
            allow_download: true,
            description: "description".into(),
            tags: vec!["one".into(), "two".into()],
            ..Default::default()
        },
    };
    let request = register.request(&cx).unwrap();
    let f = fields(&request);
    assert_eq!(request.url.path(), "/movie/insert-mvinfo");
    assert!(matches!(request.body, Body::Form { .. }));
    assert_eq!(f["mv_allow_down"], "1");
    assert_eq!(f["mv_tag"], "one|two");
    assert_eq!(f["mv_width"], "640");
    let registered = register
        .decode(
            br#"{"result":true,"mv_no":10,"mv_token":"private-movie-token","mv_thumb":"thumb"}"#,
        )
        .unwrap();
    assert!(!format!("{registered:?}").contains("private-movie-token"));
    let mut draft = PostDraft::text("title", "body");
    draft.content.push(ContentBlock::Movie(registered));
    let request = WritePost {
        gallery: gallery(),
        draft,
        edit: None,
    }
    .request(&cx)
    .unwrap();
    let f = fields(&request);
    assert_eq!(f["write_movie"], "1");
    assert_eq!(f["memo_block[1]"], "Dc_App_Movie_0");
    assert_eq!(f["movie_data[0]"], "10|private-movie-token|77");
}

#[derive(Clone, Default)]
struct Recording {
    requests: Arc<Mutex<Vec<Request>>>,
    responses: Arc<Mutex<VecDeque<Response>>>,
}

impl Recording {
    fn with(bodies: &[&'static [u8]]) -> Self {
        let result = Self::default();
        result
            .responses
            .lock()
            .unwrap()
            .extend(bodies.iter().map(|body| Response::json(*body)));
        result
    }
    fn client(&self) -> Client {
        Client::builder(self.clone())
            .identity(context().identity.unwrap())
            .session(context().session)
            .build()
            .unwrap()
    }
}

#[async_trait::async_trait]
impl Transport for Recording {
    async fn send(&self, request: Request) -> Result<Response> {
        self.requests.lock().unwrap().push(request);
        self.responses
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| Error::Transport("unexpected request".into()))
    }
}

#[tokio::test]
async fn comment_edit_is_one_mutation_and_never_delete_then_repost() {
    let transport = Recording::with(&[
        include_bytes!("fixtures/post.json"),
        br#"{"total_comment":1,"comment_list":[{"comment_no":15}]}"#,
        br#"{"result":true,"memo":"old","modify_remain":2}"#,
        br#"{"result":true,"data":15,"modify_remain":1}"#,
    ]);
    let client = transport.client();
    let post = client
        .gallery(gallery())
        .unwrap()
        .post(post())
        .await
        .unwrap();
    let comments = post.comments().send().await.unwrap();
    let target = &comments[0];
    assert_eq!(target.edit_info().await.unwrap().text, "old");
    let result = target.edit("edited").await.unwrap();
    assert_eq!(result.id, Some(comment()));
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 4);
    assert_eq!(fields(&requests[3])["mode"], "com_modify");
    assert!(
        requests
            .iter()
            .all(|request| !request.url.path().contains("comment_del"))
    );
}

#[tokio::test]
async fn movie_pipeline_stops_at_restriction_failure_and_on_invalid_input() {
    let transport = Recording::with(&[br#"{"result":false,"cause":"upload_restricted"}"#]);
    let client = transport.client();
    assert!(matches!(
        client
            .gallery(gallery())
            .unwrap()
            .upload_movie(file(), MovieOptions::default())
            .await,
        Err(Error::Api { .. })
    ));
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
    let transport = Recording::default();
    let client = transport.client();
    assert!(
        client
            .gallery(gallery())
            .unwrap()
            .upload_movie(
                file(),
                MovieOptions {
                    tags: vec!["invalid|tag".into()],
                    ..Default::default()
                }
            )
            .await
            .is_err()
    );
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn high_level_movie_pipeline_runs_once_per_stage() {
    let transport = Recording::with(&[br#"{"result":true}"#, br#"{"file_no":77,"width":640,"height":480,"thum_url_arr":["https://example.invalid/t.jpg"]}"#, br#"{"result":true,"mv_no":10,"mv_token":"token"}"#]);
    let movie = transport
        .client()
        .gallery(gallery())
        .unwrap()
        .upload_movie(file(), MovieOptions::default())
        .await
        .unwrap();
    assert_eq!(movie.file_id, 77);
    assert_eq!(movie.id, 10);
    assert_eq!(transport.requests.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn new_member_and_management_methods_reject_missing_sessions_without_io() {
    let transport = Recording::default();
    let client = Client::builder(transport.clone())
        .identity(AppIdentity::new("app").unwrap())
        .session(Session::Guest(Guest::new("guest", "pw").unwrap()))
        .build()
        .unwrap();
    assert!(client.managed_galleries().await.is_err());
    assert!(client.joined_mini_galleries().await.is_err());
    let gallery = client.gallery(gallery()).unwrap();
    assert!(gallery.join_mini(None).await.is_err());
    assert!(gallery.leave_mini().await.is_err());
    assert!(gallery.management().toggle_notice(post()).await.is_err());
    assert!(
        gallery
            .management()
            .block_user(post(), BlockOptions::default())
            .await
            .is_err()
    );
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[test]
fn media_endpoints_can_be_overridden_without_changing_other_bases() {
    let endpoints = Endpoints::default()
        .with_mobile_web("http://127.0.0.1:1234/mobile/")
        .unwrap()
        .with_movie_upload("http://127.0.0.1:1234/video/")
        .unwrap();
    let cx = Context {
        endpoints,
        ..context()
    };
    assert_eq!(
        UploadMovie {
            gallery: gallery(),
            file: file()
        }
        .request(&cx)
        .unwrap()
        .url
        .path(),
        "/video/movie_upload_v1.php"
    );
    assert_eq!(
        management_link(&cx, &gallery()).unwrap().path(),
        "/mobile/management/minor/main/programming"
    );
    assert!(
        Endpoints::default()
            .with_mobile_web("https://user:password@example.invalid/")
            .is_err()
    );
}

#[test]
fn optional_gallery_fields_and_legacy_adjacent_links_are_preserved() {
    let result: PostList = decode(br#"{"gall_info":[{"gall_title":"test","captcha":null,"membership":"N","member_join":"Y","use_list_fix":"N","relation_gall":{"other":"Other title"},"total_member":"5"}],"gall_list":[{"no":42,"subject":"title","voice_icon":"Y","recommend_icon":"Y","total_voice":"3","level":"7"}]}"#).unwrap();
    let info = &result.gallery[0];
    assert_eq!(info.captcha, None);
    assert_eq!(info.membership, Some(false));
    assert_eq!(info.member_join, Some(true));
    assert_eq!(info.use_list_fix, Some(false));
    assert_eq!(info.total_member, Some(5));
    assert_eq!(info.related_galleries["other"], "Other title");
    assert!(result.posts[0].has_voice);
    assert!(result.posts[0].has_recommendation_icon);
    assert_eq!(result.posts[0].voice_count, 3);
    let result: Post = decode(br#"{"view_info":{"no":42,"subject":"title","prev_link":"41","prev_subject":"previous","next_link":"0","realtime_l_chk":"Y","commentDel_scope":"1"},"view_main":{"memo":"body"}}"#).unwrap();
    assert_eq!(result.info.previous().unwrap().id, 41);
    assert!(result.info.next().is_none());
    assert!(result.info.realtime_check);
    assert!(result.info.comment_delete_scope);
}

#[test]
fn comments_expose_edit_permissions_and_zero_is_an_absent_mutation_identifier() {
    let comment: Comment = serde_json::from_str(
        r#"{"comment_no":"15","modify_scope":"Y","modify_remain":"0","is_modified":true}"#,
    )
    .unwrap();
    assert!(comment.can_modify);
    assert!(comment.is_modified);
    assert_eq!(comment.modify_remain, Some(0));
    let result: CommentWriteResult = decode(br#"{"result":true,"data":0}"#).unwrap();
    assert_eq!(result.id, None);
}

#[test]
fn management_links_remove_only_known_gallery_prefixes() {
    assert_eq!(
        management_link(&context(), &GalleryId::new("mi$my_gallery").unwrap())
            .unwrap()
            .path(),
        "/management/minor/main/my_gallery"
    );
    assert_eq!(
        management_link(&context(), &GalleryId::new("pr$my_gallery").unwrap())
            .unwrap()
            .path(),
        "/management/minor/main/my_gallery"
    );
    assert!(GalleryId::new("bad$my_gallery").is_err());
    assert!(GalleryId::new("mi$../other").is_err());
    let request = AddFavorite {
        gallery: gallery(),
        title: "갤러리 + &".into(),
    }
    .request(&context())
    .unwrap();
    assert_eq!(fields(&request)["gall_nm"], "갤러리 + &");
    assert_eq!(fields(&request)["mode"], "favori_gall");
}

#[test]
fn edit_drafts_allow_explicit_replacement_of_unknown_media_without_silent_loss() {
    let mut info = edit_info();
    info.memo[1].insert("tag_value".into(), "unsupported_media".into());
    assert!(info.clone().into_draft().is_err());
    let draft = info
        .clone()
        .into_draft_with_replacements([(1, ContentBlock::Text("explicit replacement".into()))])
        .unwrap();
    assert!(
        matches!(&draft.content[1], ContentBlock::Text(text) if text == "explicit replacement")
    );
    assert!(
        WritePost {
            gallery: gallery(),
            draft,
            edit: Some(post())
        }
        .request(&context())
        .is_ok()
    );
    assert!(
        info.into_draft_with_replacements([(99, ContentBlock::Text("unknown index".into()))])
            .is_err()
    );
    assert_eq!(
        decode_html_entities("&amp;lt; &#x1f600; &unknown;"),
        "&lt; 😀 &unknown;"
    );
}

#[test]
fn replaced_image_blocks_still_reserve_their_original_slots() {
    let mut info = edit_info();
    info.file.clear();
    info.memo[1].insert("tag_value".into(), "Dc_App_Img_5".into());
    let mut draft = info
        .into_draft_with_replacements([(1, ContentBlock::Text("replacement".into()))])
        .unwrap();
    draft.content.push(ContentBlock::Image(MediaFile::new(
        "new.png",
        "image/png",
        bytes::Bytes::from_static(b"image"),
    )));
    let request = WritePost {
        gallery: gallery(),
        draft,
        edit: Some(post()),
    }
    .request(&context())
    .unwrap();
    assert_eq!(fields(&request)["memo_block[2]"], "Dc_App_Img_6");
    if let Body::Multipart { files, .. } = request.body {
        assert_eq!(files[0].field, "upload[6]");
    }
    let mut info = edit_info();
    info.head_text.clear();
    assert!(info.into_draft().is_err());
}

#[test]
fn html_entity_decoding_handles_long_runs_without_terminators() {
    let input = "&".repeat(10_000);
    assert_eq!(decode_html_entities(&input), input);
    assert_eq!(
        decode_html_entities(&format!("{input}#x1f600;")),
        format!("{}😀", "&".repeat(9_999))
    );
    assert_eq!(decode_html_entities("&한글; &amp;"), "&한글; &");
}
