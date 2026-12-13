#![cfg(not(target_arch = "wasm32"))]

use libdcinside::{
    AppIdentity, Client, Context, Error, GalleryId, MemberSession, PostId, Result, Session,
    http::{Body, Request, Response, Transport},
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
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect(),
        _ => panic!("expected form"),
    }
}
fn edit_info() -> EditPostInfo {
    decode(include_bytes!("fixtures/edit_special.json")).unwrap()
}
fn edit_request(draft: PostDraft) -> Result<Request> {
    WritePost {
        gallery: gallery(),
        draft,
        edit: Some(post()),
    }
    .request(&context())
}
fn existing_movie() -> ExistingMovie {
    match &edit_info().into_draft().unwrap().content[3] {
        ContentBlock::ExistingMovie(movie) => movie.clone(),
        _ => panic!("expected existing movie"),
    }
}

#[test]
fn list_exposes_special_content_and_matched_comments_without_fetching_posts() {
    let posts: PostList = decode(br#"{
        "gall_info": [], "gall_list": [
            {"no":"42","subject":"test","movie_icon":"Y","poll_icon":true,"ai_icon":1,
             "pum_chk":"Y","secret":"1","fixtop":true,"spoiler":"blur","is_spoiler_headtext":true,
             "thumbnail":"https://example.invalid/thumb","comment_no":"88","comment_memo":"<b>match</b>"},
            {"no":43,"subject":"plain","comment_no":0}
        ]}"#).unwrap();
    let special = &posts.posts[0];
    assert!(special.has_poll && special.has_ai && special.has_movie && special.is_repost);
    assert!(special.is_pinned && special.is_secret && special.is_spoiler_headtext);
    assert_eq!(
        special.thumbnail.as_deref(),
        Some("https://example.invalid/thumb")
    );
    assert_eq!(special.matched_comment.unwrap().get(), 88);
    assert_eq!(
        special.matched_comment_html.as_deref(),
        Some("<b>match</b>")
    );
    assert!(!posts.posts[1].has_poll);
    assert!(posts.posts[1].matched_comment.is_none());
}

#[test]
fn repost_source_and_permissions_handle_incomplete_original_posts() {
    let mut post_data: Post = decode(br#"{
        "view_info":{"no":12,"subject":"repost","spoiler":"blur","headid":"3","use_txtcon":"Y",
            "txtcon_limit":2,"not_allowed_pum":true,"no_comment":"1","board_modify_scope":1},
        "view_main":{"memo":"<p>body</p>","nonrecomm_use":"N","pum_cnt":"4","pum_info":{
            "gall_id":"programming","gall_no":"42","subject":"original","memo":"<div>original</div>",
            "hit_cnt":"100","recommend_cnt":5,"comment_cnt":3}}
    }"#).unwrap();
    let info = &post_data.info;
    assert_eq!(info.head_id, Some(3));
    assert_eq!(info.spoiler.as_deref(), Some("blur"));
    assert_eq!(info.text_con_enabled, Some(true));
    assert_eq!(info.text_con_limit.as_deref(), Some("2"));
    assert!(info.disallow_repost && info.comments_disabled);
    assert_eq!(info.modify_scope, Some(1));
    assert_eq!(post_data.body.downvotes_enabled, Some(false));
    assert_eq!(post_data.body.repost_count, 4);
    let original = post_data.body.repost.as_mut().unwrap();
    assert_eq!(original.source(), Some((gallery(), post())));
    assert_eq!(original.views, Some(100));
    assert_eq!(original.html.as_deref(), Some("<div>original</div>"));
    original.post_no = Some("0".into());
    assert!(original.source().is_none());
    let empty: PostBody = decode(br#"{"memo":"text","pum_info":[]}"#).unwrap();
    assert!(empty.repost.is_none());
}

#[test]
fn app_edit_schema_restores_poll_movie_ai_image_and_dccon_metadata() {
    let draft = edit_info().into_draft().unwrap();
    assert_eq!(draft.subject, "특수 & 블록");
    assert!(
        matches!(&draft.content[0], ContentBlock::Html(html) if html == "<div>본문 & 설명</div>")
    );
    assert!(
        matches!(&draft.content[1], ContentBlock::Poll(poll) if poll.title == "선택 & 질문" && poll.end_date.as_deref() == Some("2026-12-31 23:59"))
    );
    assert!(
        matches!(&draft.content[2], ContentBlock::AiPoll(poll) if poll.key.expose() == "private-ai-key" && poll.confirmation.as_ref().unwrap().expose() == "private-ai-confirm")
    );
    assert!(
        matches!(&draft.content[3], ContentBlock::ExistingMovie(movie) if movie.id == 101 && movie.allow_download && movie.description == "영상 A & B" && movie.tags == ["첫 번째", "둘째"])
    );
    assert!(
        matches!(&draft.content[4], ContentBlock::ExistingMovie(movie) if movie.id == 102 && !movie.allow_download)
    );
    assert!(
        matches!(&draft.content[5], ContentBlock::AiImage(image) if image.hide_prompt && image.content_image.as_deref() == Some("https://example.invalid/content"))
    );
    assert!(
        matches!(&draft.content[6], ContentBlock::DcconPair { html, detail_ids } if *detail_ids == [11, 22] && html.contains("class='bigdccon'"))
    );
    assert!(matches!(&draft.content[7], ContentBlock::ExistingImage(4)));
    assert!(matches!(&draft.content[8], ContentBlock::AutoImage(23)));
}

#[test]
fn unchanged_special_blocks_round_trip_without_uploading_existing_media() {
    let request = edit_request(edit_info().into_draft().unwrap()).unwrap();
    let f = fields(&request);
    assert_eq!(f["vote"], "private-poll-code");
    assert_eq!(f["memo_block[1]"], "Dc_App_Vote");
    assert_eq!(f["aivote"], "private-ai-key");
    assert_eq!(f["memo_block[2]"], "Dc_App_AiVote");
    assert_eq!(f["movie_data[0]"], "101|private-movie-a");
    assert_eq!(f["movie_data[1]"], "102|private-movie-b");
    assert_eq!(f["memo_block[3]"], "Dc_App_Movie_0");
    assert_eq!(f["memo_block[4]"], "Dc_App_Movie_1");
    assert_eq!(f["memo_block[5]"], "Dc_App_Ai_0");
    assert_eq!(f["aiImg[0][img]"], "ai-image-reference");
    assert_eq!(f["aiImg[0][hide_prompt]"], "1");
    assert_eq!(f["aiImg[0][ct_img]"], "https://example.invalid/content");
    assert_eq!(f["detail_idx[6]"], "11|dccon|22");
    assert!(!f.contains_key("detail_idx[0]"));
    assert_eq!(f["memo_block[7]"], "Dc_App_Img_4");
    assert_eq!(f["memo_block[8]"], "Dc_App_zzal_23");
    assert!(matches!(&request.body, Body::Multipart { files, .. } if files.is_empty()));
}

#[test]
fn raw_dccon_pair_urls_are_restored_without_losing_their_size_or_order() {
    let mut info = edit_info();
    let pair = info
        .memo
        .iter_mut()
        .find(|block| block.contains_key("memo_block_6"))
        .unwrap();
    pair.insert(
        "memo_block_6".into(),
        "//example.invalid/a?a=1&amp;b=2|dccon|https://example.invalid/b".into(),
    );
    let draft = info.clone().into_draft().unwrap();
    let ContentBlock::DcconPair { html, detail_ids } = &draft.content[6] else {
        panic!("expected paired dccon")
    };
    assert_eq!(detail_ids, &[11, 22]);
    assert_eq!(
        html,
        "<img src='https://example.invalid/a?a=1&amp;b=2' class='bigdccon'/><img src='https://example.invalid/b' class='bigdccon'/>"
    );
    assert_eq!(
        fields(&edit_request(draft).unwrap())["detail_idx[6]"],
        "11|dccon|22"
    );
    let pair = info
        .memo
        .iter_mut()
        .find(|block| block.contains_key("memo_block_6"))
        .unwrap();
    pair.insert(
        "memo_block_6".into(),
        "https://example.invalid/only-one".into(),
    );
    assert!(info.into_draft().is_err());
}

#[test]
fn image_hash_follows_original_file_slot_until_deleted() {
    let mut info = edit_info();
    info.file[0].insert("phash".into(), "image-hash".into());
    let mut draft = info.into_draft().unwrap();
    draft.content.swap(7, 0);
    let request = edit_request(draft.clone()).unwrap();
    assert_eq!(fields(&request)["phash[4]"], "image-hash");
    assert_eq!(fields(&request)["memo_block[0]"], "Dc_App_Img_4");
    draft.content.remove(0);
    draft.edit_state.as_mut().unwrap().deleted_images.push(4);
    let request = edit_request(draft).unwrap();
    assert!(
        !fields(&request)
            .keys()
            .any(|name| name.starts_with("phash["))
    );
}

#[test]
fn post_options_and_external_video_preserve_query_characters_and_line_breaks() {
    let mut draft = PostDraft::text("제목", "본문");
    draft.settings = PostSettings {
        quick: true,
        use_gallery_nickname: true,
        disallow_repost: true,
        exclude_from_realtime_best: true,
        ..Default::default()
    };
    draft.content.push(ContentBlock::Html(
        "<div class='dc-external-video'>https://example.invalid/?a=b+c&q=d e</div>".into(),
    ));
    draft.content.push(ContentBlock::Html("a\nb".into()));
    let request = WritePost {
        gallery: gallery(),
        draft,
        edit: None,
    }
    .request(&context())
    .unwrap();
    let f = fields(&request);
    for name in [
        "is_quick",
        "use_gall_nickname",
        "not_allowed_pum",
        "realtime_best_exclusion_requested",
    ] {
        assert_eq!(f[name], "1");
    }
    assert!(f["memo_block[1]"].contains("https://example.invalid/?a=b%2Bc&q=d%20e"));
    assert_eq!(f["memo_block[2]"], "a\nb");
    let mut draft = edit_info().into_draft().unwrap();
    draft.settings.exclude_from_realtime_best = true;
    assert!(edit_request(draft).is_err());
}

#[test]
fn reordered_media_uses_new_sequence_and_keeps_original_references() {
    let mut draft = edit_info().into_draft().unwrap();
    draft.content.swap(3, 4);
    let registered = RegisterMovieInfo {
        gallery: gallery(),
        movie: UploadedMovie {
            file_id: 77,
            width: 640,
            height: 480,
            thumbnails: vec![],
            message: None,
        },
        options: MovieOptions::default(),
    }
    .decode(br#"{"result":true,"mv_no":103,"mv_token":"new-token"}"#)
    .unwrap();
    draft.content.insert(4, ContentBlock::Movie(registered));
    draft.content.push(ContentBlock::AiImage(AiImage {
        image: "second-ai-image".into(),
        hide_prompt: false,
        content_image: None,
    }));
    draft.content.push(ContentBlock::Image(MediaFile::new(
        "new.png",
        "image/png",
        bytes::Bytes::from_static(b"image"),
    )));
    let request = edit_request(draft).unwrap();
    let f = fields(&request);
    assert_eq!(f["movie_data[0]"], "102|private-movie-b");
    assert_eq!(f["movie_data[1]"], "103|new-token|77");
    assert_eq!(f["movie_data[2]"], "101|private-movie-a");
    assert_eq!(f["aiImg[1][img]"], "second-ai-image");
    assert_eq!(f["aiImg[1][hide_prompt]"], "0");
    assert!(!f.contains_key("aiImg[1][ct_img]"));
    assert_eq!(f["memo_block[11]"], "Dc_App_Img_5");
    assert!(
        matches!(&request.body, Body::Multipart { files, .. } if files.len() == 1 && files[0].field == "upload[5]")
    );
}

#[test]
fn missing_or_ambiguous_special_metadata_requires_explicit_replacement() {
    for kind in ["poll", "ai poll", "movie", "AI image"] {
        let mut info = edit_info();
        match kind {
            "poll" => info.poll.clear(),
            "ai poll" => info.aivote.clear(),
            "movie" => info.movie.clear(),
            _ => info.ai_images.clear(),
        }
        assert!(info.into_draft().is_err(), "{kind}");
    }
    let mut info = edit_info();
    info.movie.push(info.movie[0].clone());
    assert!(info.clone().into_draft().is_err());
    let draft = info
        .into_draft_with_replacements([(4, ContentBlock::Text("영상을 제거했습니다".into()))])
        .unwrap();
    assert!(matches!(draft.content[4], ContentBlock::Text(_)));
    let mut info = edit_info();
    info.poll.clear();
    assert!(
        info.into_draft_with_replacements([(1, ContentBlock::Text("removed poll".into()))])
            .is_ok()
    );
    let mut info = edit_info();
    info.movie[1].insert("mv_token".into(), "bad|token".into());
    assert!(info.into_draft().is_err());
}

#[test]
fn malformed_body_keys_and_duplicate_block_positions_are_rejected() {
    let mut info = edit_info();
    info.memo[1].insert("memo_block_invalid".into(), "content".into());
    assert!(info.into_draft().is_err());
    let mut info = edit_info();
    info.memo.push(info.memo[1].clone());
    assert!(info.into_draft().is_err());
    let mut info = edit_info();
    info.memo[3].insert("tag_value".into(), "Dc_App_Movie_invalid".into());
    assert!(info.into_draft().is_err());
    let mut info = edit_info();
    info.movie[0].insert("memo_block_invalid".into(), "102".into());
    assert!(info.into_draft().is_err());
    let mut info = edit_info();
    info.movie[0].insert("4".into(), "999".into());
    assert!(info.into_draft().is_err());
}

#[test]
fn existing_poll_references_remain_bound_to_their_original_post() {
    let original = edit_info().into_draft().unwrap();
    for position in [1, 2] {
        let mut info = edit_info();
        info.id = PostId::new(43).unwrap();
        let mut draft = info.into_draft().unwrap();
        draft.content[position] = original.content[position].clone();
        assert!(
            WritePost {
                gallery: gallery(),
                draft,
                edit: Some(PostId::new(43).unwrap())
            }
            .request(&context())
            .is_err()
        );
    }
    let ContentBlock::Poll(poll) = &original.content[1] else {
        unreachable!()
    };
    assert!(
        UpdatePollEnd {
            gallery: gallery(),
            post: PostId::new(43).unwrap(),
            poll: poll.clone(),
            end_date: None
        }
        .request(&context())
        .is_err()
    );
}

#[test]
fn post_payload_rejects_duplicate_polls_and_invalid_ai_images() {
    for position in [1, 2] {
        let mut draft = edit_info().into_draft().unwrap();
        draft.content.push(draft.content[position].clone());
        assert!(edit_request(draft).is_err());
    }
    let mut draft = PostDraft::text("title", "body");
    draft.content.push(ContentBlock::AiImage(AiImage {
        image: String::new(),
        hide_prompt: false,
        content_image: None,
    }));
    assert!(
        WritePost {
            gallery: gallery(),
            draft,
            edit: None
        }
        .request(&context())
        .is_err()
    );
}

#[test]
fn existing_movies_cannot_be_reused_in_another_post() {
    let mut draft = PostDraft::text("title", "body");
    draft
        .content
        .push(ContentBlock::ExistingMovie(existing_movie()));
    assert!(
        WritePost {
            gallery: gallery(),
            draft,
            edit: None
        }
        .request(&context())
        .is_err()
    );
    let mut info = edit_info();
    info.id = PostId::new(43).unwrap();
    let mut draft = info.into_draft().unwrap();
    draft
        .content
        .push(ContentBlock::ExistingMovie(existing_movie()));
    assert!(
        WritePost {
            gallery: gallery(),
            draft,
            edit: Some(PostId::new(43).unwrap())
        }
        .request(&context())
        .is_err()
    );
}

#[test]
fn poll_creation_keeps_choice_image_indices_and_decodes_confirmation_from_cause() {
    let mut options = PollOptions::new("질문 & +", ["하나 & +", "둘"]);
    options.max_choices = Some(2);
    options.preview_results = true;
    options.end_date = Some("2026-12-31 23:59".into());
    options.choices[1].image = Some(MediaFile::new(
        "option.png",
        "image/png",
        bytes::Bytes::from_static(b"image"),
    ));
    let endpoint = CreatePoll {
        gallery: gallery(),
        options,
    };
    let request = endpoint.request(&context()).unwrap();
    assert_eq!(request.url.path(), "/_app_vote_upload.php");
    let f = fields(&request);
    assert_eq!(f["app_id"], "app-id");
    assert_eq!(f["user_id"], "member-id");
    assert_eq!(f["client_token"], "client-token");
    assert_eq!(f["voteItem[0]"], "하나 & +");
    assert_eq!(f["multi_cnt"], "2");
    assert_eq!(f["multi"], "1");
    assert_eq!(f["preview"], "1");
    assert_eq!(f["end_date_set"], "1");
    assert!(
        matches!(&request.body, Body::Multipart { files, .. } if files.len() == 1 && files[0].field == "vote_img[1]")
    );
    let poll = endpoint
        .decode(br#"[{"result":"true","cause":"new-poll-code"}]"#)
        .unwrap();
    assert_eq!(poll.confirmation.expose(), "new-poll-code");
    assert!(matches!(
        endpoint.decode(br#"{"result":false,"cause":"denied"}"#),
        Err(Error::Api { .. })
    ));
    assert!(endpoint.decode(br#"{"result":true}"#).is_err());
    assert!(
        endpoint
            .decode(br#"{"result":true,"cause":false}"#)
            .is_err()
    );
    let mut draft = PostDraft::text("투표", "설명");
    draft.content.push(ContentBlock::Poll(poll));
    let request = WritePost {
        gallery: gallery(),
        draft,
        edit: None,
    }
    .request(&context())
    .unwrap();
    assert_eq!(fields(&request)["vote"], "new-poll-code");
}

#[test]
fn poll_defaults_and_invalid_options_do_not_guess_membership_requirements() {
    let mut cx = context();
    cx.session = Session::Anonymous;
    let endpoint = CreatePoll {
        gallery: gallery(),
        options: PollOptions::new("Question", ["a", "b"]),
    };
    let request = endpoint.request(&cx).unwrap();
    let f = fields(&request);
    assert_eq!(f["permission"], "A");
    assert!(!f.contains_key("user_id"));
    assert!(!f.contains_key("multi_cnt"));
    assert_eq!(f["end_date_set"], "0");
    for options in [
        PollOptions::new("", ["a", "b"]),
        PollOptions::new("q", ["a"]),
        PollOptions::new("q", ["a", " "]),
    ] {
        assert!(
            CreatePoll {
                gallery: gallery(),
                options
            }
            .request(&context())
            .is_err()
        );
    }
    let mut endpoint = endpoint;
    endpoint.options.max_choices = Some(1);
    assert!(endpoint.request(&context()).is_err());
    endpoint.options.max_choices = Some(3);
    assert!(endpoint.request(&context()).is_err());
}

#[test]
fn permissions_and_deadlines_use_the_format_of_each_poll_type() {
    let end = PollDeadline::new(2024, 2, 29, 9, 5).unwrap();
    assert_eq!(end.regular(), "2024-02-29 09:05");
    assert_eq!(end.ai(), "202402290905");
    assert!(PollDeadline::new(2025, 2, 29, 9, 5).is_err());
    assert!(PollDeadline::new(2024, 2, 29, 24, 0).is_err());
    let mut regular = PollOptions::new("Q", ["a", "b"]);
    regular.permission = PollPermission::FixedNickname.ai().into();
    regular.end_date = Some(end.regular());
    let regular = CreatePoll {
        gallery: gallery(),
        options: regular,
    }
    .request(&context())
    .unwrap();
    assert_eq!(fields(&regular)["permission"], "M");
    assert_eq!(fields(&regular)["end_date"], "2024-02-29 09:05");
    let mut ai = CreateAiPoll {
        gallery: gallery(),
        options: AiPollRequest::new("Q", "text"),
    };
    ai.options.permission = PollPermission::GalleryMember.regular().into();
    for date in [String::new(), "max".into(), end.ai()] {
        ai.options.end_date = Some(date.clone());
        let request = ai.request(&context()).unwrap();
        assert_eq!(fields(&request)["permission"], "member");
        assert_eq!(fields(&request)["ends_at"], date);
    }
}

#[test]
fn poll_modification_only_sends_supported_end_date_fields() {
    let poll = match &edit_info().into_draft().unwrap().content[1] {
        ContentBlock::Poll(poll) => poll.clone(),
        _ => unreachable!(),
    };
    let endpoint = UpdatePollEnd {
        gallery: gallery(),
        post: post(),
        poll,
        end_date: None,
    };
    let request = endpoint.request(&context()).unwrap();
    let f = fields(&request);
    assert_eq!(request.url.path(), "/api/votemodify");
    assert!(matches!(request.body, Body::Form { .. }));
    assert_eq!(f["vote_confirm"], "private-poll-code");
    assert_eq!(f["no"], "42");
    assert_eq!(f["end_date_set"], "0");
    assert!(!f.contains_key("end_date"));
    assert!(!f.contains_key("title"));
    assert!(
        UpdatePollEnd {
            gallery: "other".parse().unwrap(),
            ..endpoint
        }
        .request(&context())
        .is_err()
    );
}

#[test]
fn ai_poll_generation_read_and_partial_save_use_separate_requests() {
    let endpoint = CreateAiPoll {
        gallery: gallery(),
        options: AiPollRequest::new("질문 +", "본문 &"),
    };
    let request = endpoint.request(&context()).unwrap();
    let f = fields(&request);
    assert_eq!(request.url.path(), "/api/aivote/create");
    assert!(matches!(request.body, Body::Form { .. }));
    assert_eq!(f["permission"], "all");
    assert!(!f.contains_key("no"));
    assert!(endpoint.decode(br#"{"key":" "}"#).is_err());
    assert_eq!(f["subject"], "질문 +");
    assert_eq!(f["memo"], "본문 &");
    let poll = endpoint.decode(br#"{"key":"draft-key","status":"ready","title":"title","options":["a","b"],"multi":"1","permission":"all","ends_at":null,"frame":"frame"}"#).unwrap();
    assert!(poll.multiple);
    let reference = poll.attachment().unwrap();
    let read = ReadAiPoll {
        gallery: gallery(),
        poll: reference.clone(),
    }
    .request(&context())
    .unwrap();
    assert_eq!(read.url.path(), "/api/aivote/draft");
    assert!(matches!(read.body, Body::Form { .. }));
    assert_eq!(fields(&read)["key"], "draft-key");
    let save = SaveAiPoll {
        gallery: gallery(),
        poll: reference.clone(),
        changes: AiPollChanges {
            options: Some(vec!["수정 &".into(), "둘 +".into()]),
            multiple: Some(false),
            end_date: Some(String::new()),
            ..Default::default()
        },
    }
    .request(&context())
    .unwrap();
    let f = fields(&save);
    assert_eq!(save.url.path(), "/api/aivote/draft_save");
    assert!(matches!(save.body, Body::Form { .. }));
    assert_eq!(f["options[0]"], "수정 &");
    assert_eq!(f["multi"], "0");
    assert_eq!(f["ends_at"], "");
    assert!(!f.contains_key("title"));
    assert!(!f.contains_key("permission"));
    assert!(
        ReadAiPoll {
            gallery: "other".parse().unwrap(),
            poll: reference
        }
        .request(&context())
        .is_err()
    );
    assert!(
        endpoint
            .decode(br#"{"result":true,"title":"missing key"}"#)
            .is_err()
    );
}

#[test]
fn movie_metadata_update_returns_refreshed_token_for_subsequent_post_edit() {
    let mut movie = existing_movie();
    movie.description = "설명 + &".into();
    movie.tags = vec!["one".into(), "two".into()];
    movie.allow_download = false;
    let endpoint = UpdateMovieInfo {
        gallery: gallery(),
        movie,
    };
    let request = endpoint.request(&context()).unwrap();
    let f = fields(&request);
    assert_eq!(request.url.path(), "/movie/modify-mvinfo");
    assert!(matches!(request.body, Body::Form { .. }));
    assert_eq!(f["mv_token"], "private-movie-a");
    assert_eq!(f["mv_no"], "101");
    assert_eq!(f["mv_allow_down"], "0");
    assert_eq!(f["mv_desc"], "설명 + &");
    assert_eq!(f["mv_tag"], "one|two");
    let updated = endpoint
        .decode(br#"{"result":true,"mv_no":"101","mv_token":"refreshed-token"}"#)
        .unwrap();
    let mut draft = edit_info().into_draft().unwrap();
    draft.content[3] = ContentBlock::ExistingMovie(updated);
    let request = edit_request(draft).unwrap();
    assert_eq!(fields(&request)["movie_data[0]"], "101|refreshed-token");
}

#[test]
fn special_content_debug_redacts_private_references() {
    let info = edit_info();
    let raw_debug = format!("{info:?}");
    let draft_debug = format!("{:?}", info.into_draft().unwrap());
    for token in [
        "private-poll-code",
        "private-ai-key",
        "private-ai-confirm",
        "private-movie-a",
        "private-movie-b",
    ] {
        assert!(!raw_debug.contains(token));
        assert!(!draft_debug.contains(token));
    }
}

fn frames(html: &str) -> Vec<PollFrame> {
    let body: PostBody = serde_json::from_value(serde_json::json!({ "memo": html })).unwrap();
    body.poll_frames()
}

#[test]
fn poll_frames_decode_html_and_ignore_inert_or_unrelated_content() {
    let frames = frames(
        r#"
        <!-- <iframe src='/poll'></iframe> -->
        <script>const hidden = "<iframe src='/poll'></iframe>"</script>
        <template><iframe src='/poll'></iframe></template>
        <iframe src='/poll' srcdoc='other'></iframe>
        <iframe src='https://gall.dcinside.com.example.invalid/board/poll/vote'></iframe>
        <iframe src='https://test@m.dcinside.com/poll'></iframe>
        <iframe src='https://m.dcinside.com:8080/poll'></iframe>
        <iframe src='https://gall.dcinside.com/board/list'></iframe>
        <IFRAME id='vote_iframe_42' SRC='//gall.dcinside.com/board/poll/vote?id=private&amp;no=12'></IFRAME>
        <iframe id='aivote_iframe_55' src='http://m.dcinside.com/aivote/view'></iframe>
        <iframe src='/poll?no=1'></iframe>"#,
    );
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[0].kind, PollKind::Regular);
    assert_eq!(frames[0].id(), Some("vote_iframe_42"));
    assert_eq!(frames[0].url().query(), Some("id=private&no=12"));
    assert!(!format!("{frames:?}").contains("private"));
    assert_eq!(frames[1].kind, PollKind::Ai);
    assert_eq!(frames[1].url().scheme(), "https");
    assert_eq!(frames[2].url().as_str(), "https://m.dcinside.com/poll?no=1");
}

#[test]
fn ai_preview_filters_draft_events_and_produces_scoped_refresh_messages() {
    let endpoint = CreateAiPoll {
        gallery: gallery(),
        options: AiPollRequest::new("question", "text"),
    };
    assert!(endpoint.decode(br#"{"key":false}"#).is_err());
    let mut draft = endpoint.decode(br#"{"key":"private-draft","frame":"https://m.dcinside.com/aivote/preview?key=private-draft"}"#).unwrap();
    let frame = draft.preview_frame().unwrap();
    let origin = "https://m.dcinside.com";
    assert_eq!(frame.id(), Some("aivote_draft"));
    assert_eq!(frame.kind, PollKind::Ai);
    assert!(
        !format!("{draft:?} {frame:?} {:?}", draft.attachment().unwrap()).contains("private-draft")
    );
    for ignored in [
        r#"{"dcKey":"aivote_height","height":12}"#,
        r#"{"dcKey":"aivote_edit","key":"different"}"#,
        r#"{"dcKey":"votelogin","key":"private-draft"}"#,
    ] {
        assert!(frame.event(origin, ignored.as_bytes()).unwrap().is_none());
    }
    assert!(matches!(
        frame
            .event(origin, br#"{"dcKey":"aivote_edit","key":"private-draft"}"#)
            .unwrap(),
        Some(PollEvent::EditRequested)
    ));
    assert!(matches!(
        frame
            .event(
                origin,
                br#"{"dcKey":"aivote_height","key":"private-draft","height":64}"#
            )
            .unwrap(),
        Some(PollEvent::Resize { height: 64 })
    ));
    let refresh = frame.draft_refresh_message().unwrap();
    assert!(!format!("{refresh:?}").contains("private-draft"));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(refresh.expose()).unwrap(),
        serde_json::json!({"dcKey":"aivote_refresh","key":"private-draft"})
    );
    draft.frame = "https://example.invalid/aivote/preview".into();
    assert!(draft.preview_frame().is_none());
    assert!(
        frames("<iframe src='/poll'></iframe>")[0]
            .draft_refresh_message()
            .is_none()
    );
}

#[test]
fn poll_messages_must_match_the_frame_origin_and_id() {
    let frame = frames("<iframe id='vote_iframe_1' src='/poll'></iframe>").remove(0);
    let resize = br#"{"dcKey":"voteframe","iFrameId":"vote_iframe_1","height":"123"}"#;
    let origin = "https://m.dcinside.com";
    assert!(
        frame
            .event("https://example.invalid", resize)
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        frame.event(origin, resize).unwrap(),
        Some(PollEvent::Resize { height: 123 })
    ));
    assert!(
        frame
            .event(
                origin,
                br#"{"dcKey":"voteframe","iFrameId":"vote_iframe_2","height":10}"#
            )
            .unwrap()
            .is_none()
    );
    assert!(
        frame
            .event(origin, br#"{"dcKey":"unrelated"}"#)
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        frame.event(origin, br#"{"dcKey":"votelogin"}"#).unwrap(),
        Some(PollEvent::LoginRequired)
    ));
    assert!(
        matches!(frame.event(origin, br#"{"dcKey":"showVoteImg","imageUrl":"https://example.invalid/img"}"#).unwrap(), Some(PollEvent::ShowImage(url)) if url.path() == "/img")
    );
    for invalid in [
        r#"{"dcKey":"showVoteImg","imageUrl":"javascript:void(0)"}"#,
        r#"{"dcKey":"votefinish_pw","pollId":1}"#,
        r#"{"dcKey":"voteframe","height":4294967296}"#,
    ] {
        assert!(frame.event(origin, invalid.as_bytes()).is_err());
    }
}

#[test]
fn poll_finish_requires_an_explicit_password_and_uses_the_mobile_response_format() {
    let frame = frames("<iframe src='/poll'></iframe>").remove(0);
    let event = frame
        .event(
            "https://m.dcinside.com",
            br#"{"dcKey":"votefinish_pw","pollId":42,"pollKey":"private-key"}"#,
        )
        .unwrap();
    let Some(PollEvent::FinishRequested(prompt)) = event else {
        panic!("missing finish prompt")
    };
    assert!(!format!("{prompt:?}").contains("private-key"));
    let mut finish = FinishPoll {
        prompt,
        password: "".into(),
    };
    assert!(finish.request(&context()).is_err());
    finish.password = "test-password".into();
    let request = finish.request(&context()).unwrap();
    assert_eq!(request.url.as_str(), "https://m.dcinside.com/poll/finish");
    assert!(matches!(request.body, Body::Form { .. }));
    assert_eq!(
        fields(&request),
        BTreeMap::from([
            ("con_key", "private-key"),
            ("poll", "42"),
            ("pw", "test-password")
        ])
    );
    let success = br#"{"result":"success","msg":"done"}"#;
    assert_eq!(
        finish.decode(success).unwrap().message.as_deref(),
        Some("done")
    );
    assert!(decode::<MutationResult>(success).is_err());
    assert!(
        matches!(finish.decode(br#"{"result":"fail","msg":"rejected"}"#), Err(Error::Api { message: Some(msg), .. }) if msg == "rejected")
    );
    assert!(finish.decode(br#"{"msg":"missing status"}"#).is_err());
}

#[derive(Clone, Default)]
struct Recording {
    requests: Arc<Mutex<Vec<Request>>>,
    replies: Arc<Mutex<VecDeque<Response>>>,
}
#[async_trait::async_trait]
impl Transport for Recording {
    async fn send(&self, request: Request) -> Result<Response> {
        self.requests.lock().unwrap().push(request);
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .ok_or(Error::Protocol("unexpected request"))
    }
}

#[tokio::test]
async fn editing_special_content_does_not_implicitly_modify_or_reupload_it() {
    let transport = Recording::default();
    transport.replies.lock().unwrap().extend([
        Response::json(include_bytes!("fixtures/edit_special.json").as_slice()),
        Response::json(br#"{"result":true,"cause":"42"}"#.as_slice()),
    ]);
    let client = Client::builder(transport.clone())
        .identity(context().identity.unwrap())
        .session(context().session)
        .build()
        .unwrap();
    let gallery = client.gallery(gallery()).unwrap();
    let mut draft = gallery.edit_draft(post()).await.unwrap();
    draft.set_subject("새 제목");
    gallery.save_post(draft).await.unwrap();
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].url.path(), "/api/gall_modify.php");
    assert_eq!(requests[1].url.path(), "/_app_write_api.php");
}
