# Protocol and compatibility

The request mapping uses the Android 5.3.40 application and the earlier KotlinInside library as references. The file names below refer to the original analysis workspace. The Rust package does not bundle the extracted application or its assets.

Enable the optional `raw` feature to use `libdcinside::model`, `libdcinside::protocol` and `Client::execute`. These interfaces expose service-specific formats. For normal applications, see [Working with handles](handles.md).

## Request mapping

| Rust type or operation | Reference | Request or response details |
| --- | --- | --- |
| `ListPosts` | `smali/classes/ru.smali`, `dda.smali`, `g48.smali` | `api/gall_list_new.php` with `s_type`, `serVal`, `ser_pos`, `pageLastHeadnum`, `headid`, date, notice and recommendation filters |
| `ReadPost` | `smali/classes/yu.smali` | `api/gall_view_new.php` with `confirm_id`, `permission_pw`, `headid` and `client_id` |
| `PostSummary`, `PostInfo`, `PostBody` | `response/PostItem.smali`, `model/PostInfo.smali`, `hn8$a.smali`, `model/PumInfo.smali` | Poll, movie, AI and spoiler flags, matched comments, text sticker restrictions and repost fields `pum_cnt` and `pum_info` |
| `ReadComments` | `smali/classes/es.smali`, `tv9.smali` | `api/comment_new.php` with `style=new` or `csort`, `re_page`, `user_id`, `permission_pw` and `comment_no` |
| `ReadEditComment`, `EditComment` | `smali/classes/zr.smali`, `ot9.smali`, `vs.smali`, `es1.smali` | `api/comment_modify` reads the original. `comment_ok.php` saves `com_modify` against the existing `comment_no` and reports remaining edits |
| `WritePost` | `smali/classes/pv.smali`, `gu.smali` | `_app_write_api.php` on the upload host, `write` or `modify`, ordered `memo_block[n]` and `upload[n]` with field-specific encoding |
| `WriteComment` | `smali/classes/vs.smali` | `api/comment_ok.php` uses `com_write` or `com_reple`, original `board_id` and `best_*` fields and the target author in `reple_id` |
| Rich comments | `hu.smali`, `vs.smali`, `lt9.smali`, `rs.smali`, `model/DoubleTconInfo.smali` | Separate `detail_idx[0]` and `detail_idx[1]`, `use_bigdccon`, `txtcon_*`, `txtcon2_*`, mentions, audio and deletion permissions |
| `DeletePost`, `DeleteComment` | `smali/classes/pu.smali` | `write_pw` on `gall_del.php` and `comment_pw` on `comment_del.php` |
| `VotePost` | `smali/classes/qu.smali` | `_recommend_up.php` and `_recommend_down.php` with optional user challenge values |
| `ReadMinorGalleryInfo` | `smali/classes/nu.smali` | `api/minor_info` with the current member ID when available |
| `ManagePost` | `smali/classes/fv.smali`, `fu.smali`, KotlinInside moderation API | `_manager_request.php` with `headtext`, `notify` or `recommend` and `headtxt_no` |
| `UploadMovie`, `RegisterMovieInfo`, `UpdateMovieInfo` | `smali/classes/dw8.smali`, `sv.smali`, KotlinInside | `movie_upload_v1.php`, the `avatar` file part, `thum_count=1`, `movie/insert-mvinfo`, `movie/modify-mvinfo` and `movie_data[n]` |
| `CreatePoll`, `UpdatePollEnd` | `smali/classes/av.smali`, `r.smali`, `ve8.smali` | `_app_vote_upload.php`, per-choice image indices, the confirmation in `cause` and deadline changes at `api/votemodify` |
| `CreateAiPoll`, `ReadAiPoll`, `SaveAiPoll` | `smali/classes/r.smali`, `ms.smali`, `bs.smali`, `model/AiPoll.smali` | `api/aivote/create`, `draft` and `draft_save` with a key and changed properties only |
| `PollPermission`, `PollDeadline` | `ss7.smali`, `pi.smali`, `fd2.smali`, `b22.smali` | Regular polls use `A/M/G` and `yyyy-MM-dd HH:mm`. AI polls use `all/fixed/member` and `yyyyMMddHHmm` |
| `PollFrame` | `root/assets/content_body.js`, `vq7.smali`, `rc9.smali`, `xt8.smali` | Embedded polls, preview frames, origin and draft matching, resizing and edit events |
| `FinishPoll` | `yt5.smali`, `dk.smali`, `lu.smali`, `tu.smali`, `vu.smali` | The mobile `poll/finish` form returns a success flag and a message |
| Editing rich content | `smali/classes/com/dcinside/app/write/PostWriteActivity.smali`, `sxc.smali`, `pv.smali`, `gu.smali` | Match `memo_block_N` with `vote`, `aivote`, original or new `movie_data`, `aiImg`, automatic images and block-indexed sticker IDs |
| Membership, shortcuts and moderation | `smali/classes/yt.smali`, `eu.smali`, KotlinInside | `memberjoin_ok`, `question_memo` and management and moderation forms |
| `Search`, `SearchGalleries` | `smali/classes/qv.smali`, KotlinInside search requests | `_total_search_new.php` with `search_main` or `gall_name`. Omit `page` until the caller selects a page |
| Login, rankings, stickers and shortcuts | KotlinInside requests and response models | These operations use earlier request formats and need current server verification |
| `ReadAppCheck`, `VerifyApp` | `smali/classes/uv.smali`, `s4.smali`, `et.smali`, `root/lib/arm64-v8a/libnative-lib.so` | Registration check and verification responses for app version 5.3.40 |

## Wire formats

- Custom transports must preserve form field order, repeated keys and indexed file names. Encode form values once and leave the URL query and raw body unchanged.
- A read can go through the app gateway or directly to the requested URL. The client follows at most one validated gateway redirect. The default native transport disables automatic redirects and retries.
- Responses may contain an object or an array containing one object. The decoder accepts known numeric and Boolean encodings, including numeric strings, `Y/N` and `0/1`. Empty list fields can use `null`, `""`, `{}` or `[]`. Required IDs and structural fields are checked.
- A service rejection can arrive with HTTP status 200. The client returns `Error::Api` for a negative service result and `Error::Http` for an unsuccessful HTTP status.
- A post read checks the returned post number and any supplied gallery ID. A gallery may return its unprefixed name. The handle retains the requested gallery ID for subsequent operations.
- Plain text is HTML-escaped before encoding. Explicit HTML and sticker markup are preserved. Treat returned HTML as untrusted when rendering.

## Editing posts and comments

The edit decoder associates `memo_block_N` entries with original attachment slots and retains each image hash. A sticker URL can be converted back to the markup expected by the post form. A post stores two sticker IDs in one block while a comment submits two indexed IDs.

An existing movie retains its original reference. A new upload includes the extra uploaded file ID. Changing only a title leaves movie, poll and AI image metadata in place. To substitute a block that cannot be reconstructed, use `EditPostInfo::into_draft_with_replacements` with the original block indices and convert the result with `EditPost::try_from`.

Comment writes use the original author and featured-post metadata. Reply targets include the original comment number and author. Editing uses the same comment number and consumes one modification request. The service enforces the final permission and edit count.

## Poll lifecycle

Regular poll upload and post creation are separate operations. The combined builder validates both inputs and uploads a poll only once. An error after upload retains the poll reference so the caller can decide whether to retry. AI poll editing sends only values explicitly selected in the update.

Poll pages handle voting and result presentation. For embedded messages, the application must check the source window and pass the real origin and payload to the frame parser. The application decides whether to act on each event.

## Evidence and scope

Most mappings come from static inspection. A project smoke test on 2026-12-11 registered an app identity and read a 29-entry post listing. That historical result covers only those calls. The current automated tests use synthetic fixtures, recording transports and local HTTP servers. See [API coverage](api-coverage.md) for known limits.

The Rust implementation follows KotlinInside's GPL-3.0-only licensing. Design references include [librespot](https://github.com/librespot-org/librespot) and [reqwest](https://docs.rs/reqwest/).
