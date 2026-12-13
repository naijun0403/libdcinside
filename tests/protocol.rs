#![cfg(not(target_arch = "wasm32"))]

use base64::{Engine, engine::general_purpose::STANDARD};
use libdcinside::{
    AppIdentity, CommentId, Context, Error, GalleryId, Guest, MemberSession, Page, PostId,
    ReadRoute, Session,
    http::{Body, Method, Request},
    model::*,
    protocol::*,
};
use serde_json::json;

fn gallery() -> GalleryId {
    "programming".parse().unwrap()
}
fn post() -> PostId {
    PostId::new(42).unwrap()
}
fn cx() -> Context {
    Context {
        identity: Some(
            AppIdentity::new("app-secret")
                .unwrap()
                .with_client_token("client-secret"),
        ),
        session: Session::Member(MemberSession::new("member-secret").unwrap()),
        ..Context::default()
    }
}
fn query(request: &Request) -> std::collections::BTreeMap<String, String> {
    let url = if request.url.path().ends_with("redirect.php") {
        let hash = request
            .url
            .query_pairs()
            .find(|(key, _)| key == "hash")
            .unwrap()
            .1
            .into_owned();
        libdcinside::Url::parse(&String::from_utf8(STANDARD.decode(hash).unwrap()).unwrap())
            .unwrap()
    } else {
        request.url.clone()
    };
    url.query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect()
}
fn fields(request: &Request) -> std::collections::BTreeMap<&str, &str> {
    match &request.body {
        Body::Multipart { fields, .. } | Body::Form { fields } => fields
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect(),
        _ => panic!("expected form fields"),
    }
}

#[test]
fn validates_identifiers_and_deserialization() {
    for value in ["", "../x", "has space", "g?app_id=x", "한글", "a/b"] {
        assert!(GalleryId::new(value).is_err());
    }
    assert!(GalleryId::new("test_gallery123").is_ok());
    assert!(PostId::new(0).is_err());
    assert!(CommentId::new(0).is_err());
    assert!(Page::new(0).is_err());
    assert!(serde_json::from_value::<PostId>(json!("-1")).is_err());
    assert!(serde_json::from_value::<PostId>(json!(0)).is_err());
    assert_eq!(
        serde_json::from_value::<PostId>(json!("18446744073709551615"))
            .unwrap()
            .get(),
        u64::MAX
    );
    assert!(serde_json::from_value::<Page>(json!(4294967296_u64)).is_err());
}

#[test]
fn list_encodes_unicode_and_current_pagination_fields() {
    let request = ListPosts {
        gallery: gallery(),
        options: PostListOptions {
            page: Page::new(3).unwrap(),
            search: Some(PostSearch::new("한글 & + ?")),
            filter: ListFilter::Recommended,
            head_id: Some(0),
            search_position: Some("cursor".into()),
            last_head_number: Some("77".into()),
            ..Default::default()
        },
    }
    .request(&cx())
    .unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(request.url.path(), "/api/redirect.php");
    let q = query(&request);
    assert_eq!(q["id"], "programming");
    assert_eq!(q["page"], "3");
    assert_eq!(q["s_type"], "subject_m");
    assert_eq!(q["serVal"], "한글 & + ?");
    assert_eq!(q["headid"], "0");
    assert_eq!(q["ser_pos"], "cursor");
    assert_eq!(q["pageLastHeadnum"], "77");
    assert_eq!(q["recommend"], "1");
    assert_eq!(q["app_id"], "app-secret");
    assert_eq!(q["confirm_id"], "member-secret");
}

#[test]
fn direct_reads_and_anonymous_omissions() {
    let mut context = cx();
    context.read_route = ReadRoute::Direct;
    context.session = Session::Anonymous;
    let request = ListPosts {
        gallery: gallery(),
        options: PostListOptions::default(),
    }
    .request(&context)
    .unwrap();
    assert_eq!(request.url.path(), "/api/gall_list_new.php");
    let q = query(&request);
    assert!(!q.contains_key("confirm_id"));
    assert!(!q.contains_key("s_type"));
    assert!(!q.contains_key("headid"));
}

#[test]
fn post_reads_forward_permission_head_and_client() {
    let request = ReadPost {
        gallery: gallery(),
        post: post(),
        options: PostReadOptions {
            permission_password: Some("secret permission".into()),
            head_id: Some(5),
        },
    }
    .request(&cx())
    .unwrap();
    let q = query(&request);
    assert_eq!(q["permission_pw"], "secret permission");
    assert_eq!(q["headid"], "5");
    assert_eq!(q["client_id"], "client-secret");
}

#[test]
fn comments_support_sort_permission_focus_and_new_style() {
    let mut endpoint = ReadComments {
        gallery: gallery(),
        post: post(),
        options: CommentOptions {
            page: Some(Page::new(2).unwrap()),
            sort: CommentSort::Replies,
            permission_password: Some("pw".into()),
            focus: Some(CommentId::new(9).unwrap()),
            ..Default::default()
        },
    };
    let q = query(&endpoint.request(&cx()).unwrap());
    assert_eq!(q["re_page"], "2");
    assert_eq!(q["csort"], "reply");
    assert_eq!(q["user_id"], "member-secret");
    assert_eq!(q["permission_pw"], "pw");
    assert_eq!(q["comment_no"], "9");
    endpoint.options.new_style = true;
    let q = query(&endpoint.request(&cx()).unwrap());
    assert_eq!(q["style"], "new");
    assert!(!q.contains_key("csort"));
}

#[test]
fn decodes_mixed_scalars_and_large_ids() {
    let value: PostList = decode(include_bytes!("fixtures/posts.json")).unwrap();
    assert_eq!(value.posts[0].id.get(), 4294967300);
    assert_eq!(value.posts[0].views, 1234);
    assert!(value.posts[0].has_image);
    assert!(!value.posts[0].is_best);
    assert!(value.gallery[0].is_minor);
    assert_eq!(value.ser_pos.as_deref(), Some("next-search-position"));
    assert_eq!(value.posts[0].subject, "Rust &amp; Kotlin");
}

#[test]
fn empty_list_variants_and_info_object_are_accepted() {
    for empty in [json!(null), json!(""), json!([]), json!({})] {
        let bytes =
            serde_json::to_vec(&json!({"gall_info":{"gall_title":"empty"},"gall_list":empty}))
                .unwrap();
        let result: PostList = decode(&bytes).unwrap();
        assert!(result.posts.is_empty());
        assert_eq!(result.gallery[0].title, "empty");
    }
}

#[test]
fn post_preserves_html_and_comment_context() {
    let result: Post = decode(include_bytes!("fixtures/post.json")).unwrap();
    assert_eq!(result.info.id, post());
    assert_eq!(result.body.upvotes, 5);
    assert!(result.body.html.contains("&amp;"));
    let context = CommentContext::from(&result.info);
    assert_eq!(context.board_id, "original-author");
    assert_eq!(context.best_check.as_deref(), Some("Y"));
    assert_eq!(context.best_comment_no, 99);
}

#[test]
fn decodes_comments_and_dccon_without_losing_html() {
    let value: CommentPage = decode(include_bytes!("fixtures/comments.json")).unwrap();
    assert_eq!(value.total_comment, 2);
    assert_eq!(value.comments[0].id.get(), 100);
    assert!(!value.comments[0].is_reply);
    assert!(value.comments[1].is_reply);
    assert_eq!(value.comments[0].html, "본문 &amp; <b>태그</b>");
    assert_eq!(value.comments[1].dccon_detail_idx, 88);
}

#[test]
fn handles_bom_and_both_envelopes() {
    let value: ActionResult =
        decode(b"\xef\xbb\xbf {\"result\":\"true\",\"cause\":\"42\"}").unwrap();
    assert_eq!(value.post_id(), Some(post()));
    assert!(decode::<ActionResult>(b"[{\"result\":1}]").unwrap().result);
}

#[test]
fn malformed_and_failure_responses_do_not_become_success() {
    for body in [
        b"[]".as_slice(),
        b"{}",
        b"[{},{}]",
        b"null",
        b"<html>blocked</html>",
        b"{\"result\":\"maybe\"}",
    ] {
        assert!(decode::<ActionResult>(body).is_err());
    }
    assert!(decode::<PostList>(b"{}").is_err());
    assert!(
        matches!(decode::<ActionResult>(br#"[{"result":"N","cause":"captcha","message":"enter code","status":403}]"#), Err(Error::Api { cause, status, .. }) if cause == "captcha" && status.as_deref() == Some("403"))
    );
    let invalid: serde_json::Value = json!({"gall_info": [{"gall_title":"t"}], "gall_list":[{"no":"42","subject":"t","hit":"bad-secret-value"}]});
    let error = decode::<PostList>(&serde_json::to_vec(&invalid).unwrap()).unwrap_err();
    assert!(!error.to_string().contains("bad-secret-value"));
}

#[test]
fn write_builds_escaped_and_encoded_blocks_with_independent_image_indices() {
    let draft = PostDraft {
        subject: "제목 + &".into(),
        content: vec![
            ContentBlock::Text("<script>&\n\"'".into()),
            ContentBlock::Image(MediaFile {
                filename: "photo.png".into(),
                content_type: "image/png".into(),
                data: bytes::Bytes::from_static(b"image"),
            }),
            ContentBlock::Html("<b>raw</b>".into()),
        ],
        head: None,
        captcha: Some("typed-code".into()),
        settings: PostSettings::default(),
        edit_state: None,
    };
    let request = WritePost {
        gallery: gallery(),
        draft,
        edit: None,
    }
    .request(&cx())
    .unwrap();
    assert_eq!(
        request.url.as_str(),
        "https://upload.dcinside.com/_app_write_api.php"
    );
    let f = fields(&request);
    assert_eq!(f["subject"], percent_encode("제목 + &"));
    assert_eq!(
        f["memo_block[0]"],
        percent_encode("<div>&lt;script&gt;&amp;<br>&quot;&#39;</div>")
    );
    assert_eq!(f["memo_block[1]"], "Dc_App_Img_0");
    assert_eq!(f["memo_block[2]"], percent_encode("<b>raw</b>"));
    assert_eq!(f["code"], "typed-code");
    assert_eq!(f["mode"], "write");
    assert_eq!(f["user_id"], "member-secret");
    match request.body {
        Body::Multipart { files, .. } => {
            assert_eq!(files.len(), 1);
            assert_eq!(files[0].field, "upload[0]");
        }
        _ => panic!(),
    }
}

#[test]
fn guest_and_member_mutations_use_the_correct_password_fields() {
    let mut context = cx();
    context.session = Session::Guest(Guest::new("닉 +", "guest-password").unwrap());
    let write = WritePost {
        gallery: gallery(),
        draft: decode::<EditPostInfo>(include_bytes!("fixtures/edit_post.json"))
            .unwrap()
            .into_draft()
            .unwrap(),
        edit: Some(post()),
    }
    .request(&context)
    .unwrap();
    let f = fields(&write);
    assert_eq!(f["name"], percent_encode("닉 +"));
    assert_eq!(f["password"], "guest-password");
    assert_eq!(f["mode"], "modify");
    assert_eq!(f["no"], "42");
    assert!(!f.contains_key("write_movie"));
    assert!(!f.contains_key("user_id"));
    let request = DeletePost {
        gallery: gallery(),
        post: post(),
    }
    .request(&context)
    .unwrap();
    assert_eq!(fields(&request)["write_pw"], "guest-password");
    let request = ReadEditPost {
        gallery: gallery(),
        post: post(),
    }
    .request(&context)
    .unwrap();
    assert_eq!(fields(&request)["password"], "guest-password");
    let request = DeleteComment {
        gallery: gallery(),
        post: post(),
        comment: CommentId::new(7).unwrap(),
        context: CommentContext::default(),
    }
    .request(&context)
    .unwrap();
    assert_eq!(fields(&request)["comment_pw"], "guest-password");
}

#[test]
fn comment_page_keeps_both_dccon_ids_voice_mention_and_text_styles() {
    let data = json!({"total_comment":"3","comment_list":[
        {"comment_no":"10","level":"01","nonuser_num":7,"dccon":"a|b","dccon_type":"bigdccon","dccon_detail_idx":"11|22",
         "mention":{"name":"닉네임","target_no":9,"is_user":"1"}, "del_scope":"2","commentDel_scope":1},
        {"comment_no":"11","dccon_detail_idx":-1,"voice":"https://example.invalid/audio","mention":[],"txtcon":{}},
        {"comment_no":"12","txtcon":{"bg_color":"black","font_color":"white"},"double_con":[
            {"type":"txtcon","memo":"테스트","bg_color":"green","font_color":"yellow"},
            {"type":"dccon","dccon_detail_idx":"88","dccon_mp4":"animation.mp4"}]}
    ]});
    let page: CommentPage = decode(&serde_json::to_vec(&data).unwrap()).unwrap();
    let pair = &page.comments[0];
    assert_eq!(pair.level.as_deref(), Some("01"));
    assert_eq!(pair.nonuser_num.as_deref(), Some("7"));
    assert_eq!(pair.dccon_detail_idx, 11);
    assert_eq!(pair.second_dccon_detail_idx, Some(22));
    assert_eq!(pair.dccon_type.as_deref(), Some("bigdccon"));
    let mention = pair.mention.as_ref().unwrap();
    assert_eq!(mention.target_no.as_deref(), Some("9"));
    assert!(mention.is_user);
    assert_eq!(pair.delete_scope, Some(2));
    assert_eq!(pair.comment_delete_scope, Some(true));
    let voice = &page.comments[1];
    assert_eq!(
        voice.voice_url.as_deref(),
        Some("https://example.invalid/audio")
    );
    assert!(voice.mention.is_none() && voice.text_con.is_none());
    assert_eq!(voice.dccon_detail_idx, 0);
    let text = &page.comments[2];
    assert_eq!(text.text_con.as_ref().unwrap().background, "black");
    assert_eq!(text.double_con[0].style.foreground, "yellow");
    assert_eq!(text.double_con[1].dccon_detail_idx, Some(88));
    assert_eq!(
        text.double_con[1].dccon_mp4.as_deref(),
        Some("animation.mp4")
    );
}

fn special_comment(content: CommentContent) -> WriteComment {
    WriteComment {
        gallery: gallery(),
        post: post(),
        content,
        context: CommentContext {
            use_gallery_nickname: true,
            ..Default::default()
        },
        reply_to: None,
        captcha: None,
        random_code: None,
    }
}

#[test]
fn comment_dccons_keep_separate_ids_and_use_the_requested_size() {
    let pair = |ids| {
        special_comment(CommentContent::DcconPair {
            html: ["<img src='a'>".into(), "<img src='b'>".into()],
            detail_ids: ids,
            big: true,
        })
    };
    let request = pair([11, 22]).request(&cx()).unwrap();
    assert!(matches!(request.body, Body::Form { .. }));
    let f = fields(&request);
    assert_eq!(f["use_gall_nickname"], "1");
    assert_eq!(f["use_bigdccon"], "1");
    assert_eq!(f["detail_idx[0]"], "11");
    assert_eq!(f["detail_idx[1]"], "22");
    assert!(!f.contains_key("detail_idx"));
    assert_eq!(f["comment_memo"], "<img src='a'><img src='b'>");
    assert!(pair([11, 0]).request(&cx()).is_err());
    let request = special_comment(CommentContent::BigDccon {
        html: "<img src='a'>".into(),
        detail_id: 33,
    })
    .request(&cx())
    .unwrap();
    assert_eq!(fields(&request)["use_bigdccon"], "1");
    assert_eq!(fields(&request)["detail_idx"], "33");
}

#[test]
fn text_con_supports_single_double_and_mixed_comment_edits() {
    let text = |value: &str| TextCon {
        text: value.into(),
        style: TextConStyle {
            background: "#123456".into(),
            foreground: "#ABCDEF".into(),
        },
    };
    let edit = |second| {
        EditComment {
            gallery: gallery(),
            post: post(),
            comment: CommentId::new(12).unwrap(),
            context: CommentContext::default(),
            content: CommentContent::TextCon {
                first: text("첫째 & +"),
                second,
            },
            captcha: None,
            random_code: None,
        }
        .request(&cx())
    };
    let single = edit(None).unwrap();
    let f = fields(&single);
    assert_eq!(f["comment_memo"], "첫째 & +");
    assert_eq!(f["txtcon_bcolor"], "#123456");
    assert_eq!(f["txtcon_fcolor"], "#ABCDEF");
    assert!(!f.contains_key("txtcon2_memo"));
    let double = edit(Some(TextConPartner::Text(text("둘째")))).unwrap();
    let f = fields(&double);
    assert_eq!(f["txtcon2_memo"], "둘째");
    assert_eq!(f["txtcon2_bcolor"], "#123456");
    assert_eq!(f["txtcon2_fcolor"], "#ABCDEF");
    assert!(edit(Some(TextConPartner::Text(text("")))).is_err());
    let mixed = edit(Some(TextConPartner::Dccon {
        html: "<img src='a'>".into(),
        detail_id: 7,
        left: true,
    }))
    .unwrap();
    let f = fields(&mixed);
    assert_eq!(f["mode"], "com_modify");
    assert_eq!(f["comment_no"], "12");
    assert_eq!(f["txtcon_dccon"], "<img src='a'>");
    assert_eq!(f["txtcon_dccon_left"], "1");
    assert_eq!(f["txtcon_dccon_idx"], "7");
    assert!(!f.contains_key("detail_idx"));
}

#[test]
fn replies_keep_post_author_and_reply_author_separate() {
    let post_info: Post = decode(include_bytes!("fixtures/post.json")).unwrap();
    let request = WriteComment {
        gallery: gallery(),
        post: post(),
        context: CommentContext::from(&post_info.info),
        content: CommentContent::Text("한글 & +".into()),
        reply_to: Some(ReplyTo {
            comment: CommentId::new(15).unwrap(),
            author_id: "reply-author".into(),
        }),
        captcha: None,
        random_code: None,
    }
    .request(&cx())
    .unwrap();
    let f = fields(&request);
    assert_eq!(f["mode"], "com_reple");
    assert_eq!(f["board_id"], "original-author");
    assert_eq!(f["user_id"], "member-secret");
    assert_eq!(f["reple_id"], "reply-author");
    assert_eq!(f["best_comno"], "99");
    assert_eq!(f["comment_memo"], "한글 & +");
}

#[test]
fn invalid_requests_are_rejected_before_network() {
    let empty = Context::default();
    assert!(matches!(
        ListPosts {
            gallery: gallery(),
            options: Default::default()
        }
        .request(&empty),
        Err(Error::MissingAppIdentity)
    ));
    assert!(matches!(
        ReadMyGalleries.request(&empty),
        Err(Error::AuthenticationRequired)
    ));
    assert!(matches!(
        WritePost {
            gallery: gallery(),
            draft: PostDraft::text("title", "body"),
            edit: None
        }
        .request(&Context {
            identity: cx().identity,
            ..empty
        }),
        Err(Error::WriterRequired)
    ));
    assert!(ReadDccon { package: 0 }.request(&cx()).is_err());
}

#[test]
fn search_modes_and_dccon_modes_match_wire_values() {
    let request = SearchGalleries {
        keyword: "Rust".into(),
        page: Some(Page::new(3).unwrap()),
    }
    .request(&cx())
    .unwrap();
    let f = fields(&request);
    assert_eq!(f["search_type"], "gall_name");
    assert_eq!(f["page"], "3");
    assert_eq!(f["confirm_id"], "member-secret");
    let request = Search {
        keyword: "Rust".into(),
        page: None,
    }
    .request(&cx())
    .unwrap();
    assert_eq!(fields(&request)["search_type"], "search_main");
    assert!(!fields(&request).contains_key("page"));
    let request = ListDccon.request(&cx()).unwrap();
    assert_eq!(fields(&request)["type"], "list");
    let request = ReadDccon { package: 12 }.request(&cx()).unwrap();
    assert_eq!(fields(&request)["type"], "package_detail");
    let request = InsertDccon {
        package: 12,
        detail: 34,
    }
    .request(&cx())
    .unwrap();
    assert_eq!(fields(&request)["detail_idx"], "34");
    assert_eq!(fields(&request)["type"], "insert");
    let request = BuyDccon { package: 12 }.request(&cx()).unwrap();
    assert_eq!(fields(&request)["type"], "buy_dccon");
}

#[test]
fn major_and_minor_ranking_fields_have_different_meanings() {
    let major = Rankings {
        kind: GalleryKind::Major,
    }
    .decode(br#"[{"id":"test","category":"title","num":"1","rank":"-2","rank_type":"down"}]"#)
    .unwrap();
    assert_eq!(major[0].rank, 1);
    assert_eq!(major[0].change, -2);
    assert_eq!(major[0].direction, RankDirection::Down);
    let minor = Rankings {
        kind: GalleryKind::Minor,
    }
    .decode(
        br#"[{"id":"test","ko_name":"title","rank":"3","rank_updown":"2","rank_type":"future"}]"#,
    )
    .unwrap();
    assert_eq!(minor[0].rank, 3);
    assert_eq!(minor[0].change, 2);
    assert_eq!(minor[0].direction, RankDirection::Unknown("future".into()));
    assert!(
        Rankings {
            kind: GalleryKind::Mini
        }
        .decode(b"[]")
        .unwrap()
        .is_empty()
    );
}

#[test]
fn login_and_debug_output_do_not_expose_secrets() {
    let request = Login {
        username: "id".into(),
        password: "password-secret".into(),
    }
    .request(&cx())
    .unwrap();
    assert_eq!(request.url.as_str(), "https://msign.dcinside.com/api/login");
    assert_eq!(fields(&request)["user_pw"], "password-secret");
    let result: LoginResult = decode(
        br#"{"result":true,"user_id":"login-result-secret","user_no":123,"name":"n","stype":"N"}"#,
    )
    .unwrap();
    assert!(!format!("{result:?}").contains("login-result-secret"));
    let session = result.into_session().unwrap();
    assert_eq!(session.confirm_id(), "login-result-secret");
    for value in [
        format!("{:?}", cx()),
        format!("{request:?}"),
        format!("{session:?}"),
    ] {
        for secret in [
            "app-secret",
            "client-secret",
            "member-secret",
            "password-secret",
            "login-result-secret",
        ] {
            assert!(!value.contains(secret));
        }
    }
}

#[test]
fn configurable_endpoints_require_unambiguous_bases() {
    for url in [
        "https://example.invalid/prefix",
        "https://example.invalid/?x=1",
        "ftp://example.invalid/",
        "https://user:password@example.invalid/",
        "https://example.invalid/#fragment",
    ] {
        assert!(libdcinside::Endpoints::new(url, url, url, url).is_err());
    }
    let url = "http://127.0.0.1:1234/prefix/";
    assert!(libdcinside::Endpoints::new(url, url, url, url).is_ok());
}
