use std::collections::BTreeMap;

use super::{
    AiImage, AiPollReference, ContentBlock, EditPostInfo, ExistingMovie, PollReference, PostDraft,
    PostEditState, PostPrivacy, PostSettings, decode_html_entities,
};
use crate::{Error, Result, SecretString};

type Metadata = BTreeMap<String, String>;

impl EditPostInfo {
    pub fn into_draft(self) -> Result<PostDraft> {
        self.into_draft_with_replacements(std::iter::empty())
    }

    pub fn into_draft_with_replacements(
        self,
        replacements: impl IntoIterator<Item = (u64, ContentBlock)>,
    ) -> Result<PostDraft> {
        let mut replaced = BTreeMap::new();
        for (index, content) in replacements {
            if replaced.insert(index, content).is_some() {
                return Err(Error::InvalidInput {
                    field: "replacement block",
                    reason: "duplicate block index",
                });
            }
        }
        let mut blocks = BTreeMap::new();
        let attachments = Attachments::new(&self, &replaced)?;
        let mut state = PostEditState::new(self.gallery.clone(), self.id, self.file.len() as u64);
        for block in &self.memo {
            let marker = block.get("tag_value").map(String::as_str).unwrap_or("");
            let image = numbered_marker(marker, "Dc_App_Img_")?;
            if let Some(slot) = image {
                state.image_slots = state.image_slots.max(
                    slot.checked_add(1)
                        .ok_or(Error::Protocol("invalid image slot"))?,
                );
            }
            let mut found = false;
            for (key, value) in block {
                let Some(index) = block_index(key)? else {
                    continue;
                };
                found = true;
                if let Some(slot) = image {
                    if let Some((file, _)) = attachments.files.get(&index) {
                        if let Some(hash) = nonempty(file, "phash") {
                            state.image_hashes.insert(slot, hash);
                        }
                    }
                }
                let content = match replaced.remove(&index) {
                    Some(content) => content,
                    None => self.restore_block(&attachments, block, index, value, marker)?,
                };
                if blocks.insert(index, content).is_some() {
                    return Err(Error::Protocol("duplicate edit block index"));
                }
            }
            if !found {
                return Err(Error::Protocol("edit block is missing its index"));
            }
        }
        if !replaced.is_empty() {
            return Err(Error::InvalidInput {
                field: "replacement block",
                reason: "block index is not present in the original post",
            });
        }
        let head = self
            .head_text
            .iter()
            .find(|head| Some(head.id) == self.headid)
            .or_else(|| self.head_text.iter().find(|head| head.selected))
            .cloned();
        if self.headid.is_some_and(|id| id != 0) && head.as_ref().map(|head| head.id) != self.headid
        {
            return Err(Error::Protocol(
                "edit response is missing its current head text",
            ));
        }
        Ok(PostDraft {
            subject: decode_html_entities(&self.subject),
            content: blocks.into_values().collect(),
            head,
            captcha: None,
            settings: PostSettings {
                fixed: Some(self.fixed),
                privacy: Some(if self.secret {
                    PostPrivacy::Secret(None)
                } else {
                    PostPrivacy::Public
                }),
                ..Default::default()
            },
            edit_state: Some(state),
        })
    }

    fn restore_block(
        &self,
        attachments: &Attachments<'_>,
        block: &Metadata,
        index: u64,
        value: &str,
        marker: &str,
    ) -> Result<ContentBlock> {
        if let Some(ids) = block
            .get("dccon_idx")
            .filter(|ids| !matches!(ids.as_str(), "" | "0" | "-1"))
        {
            let big = block
                .get("dccon_type")
                .is_some_and(|kind| kind == "bigdccon");
            return restore_dccon(value, ids, big);
        }
        if marker.is_empty() {
            return Ok(ContentBlock::Html(decode_html_entities(value)));
        }
        if let Some(slot) = numbered_marker(marker, "Dc_App_Img_")? {
            return Ok(ContentBlock::ExistingImage(slot));
        }
        if marker == "Dc_App_Vote" {
            let data = attachments
                .polls
                .get(&index)
                .map(|(record, _)| *record)
                .or(attachments.unkeyed_poll)
                .ok_or(Error::Protocol("missing poll metadata"))?;
            let mut poll = PollReference::new(required(data, "vote_confirm")?)?;
            poll.title = decoded(data, "title");
            poll.end_date = nonempty(data, "end_date");
            poll.gallery = Some(self.gallery.clone());
            poll.post = Some(self.id);
            return Ok(ContentBlock::Poll(poll));
        }
        if marker == "Dc_App_AiVote" {
            let &(data, key) = attachments
                .ai_polls
                .get(&index)
                .ok_or(Error::Protocol("missing AI poll metadata"))?;
            let mut poll = AiPollReference::new(key)?;
            poll.title = decoded(data, "title");
            poll.end_date = nonempty(data, "end_date");
            poll.frame = data.get("frame").cloned().unwrap_or_default();
            poll.confirmation = nonempty(data, "vote_confirm").map(SecretString::new);
            poll.gallery = Some(self.gallery.clone());
            poll.post = Some(self.id);
            return Ok(ContentBlock::AiPoll(poll));
        }
        if numbered_marker(marker, "Dc_App_Movie_")?.is_some() {
            let &(data, number) = attachments
                .movies
                .get(&index)
                .ok_or(Error::Protocol("missing movie metadata"))?;
            let id = number
                .parse::<u64>()
                .ok()
                .filter(|id| *id != 0)
                .ok_or(Error::Protocol("invalid existing movie identifier"))?;
            let movie = ExistingMovie {
                id,
                token: SecretString::new(required(data, "mv_token")?),
                thumbnail: decoded(data, "mv_thumb"),
                description: decoded(data, "mv_desc"),
                tags: data
                    .get("mv_tags")
                    .filter(|tags| !tags.is_empty())
                    .map(|tags| tags.split('|').map(decode_html_entities).collect())
                    .unwrap_or_default(),
                allow_download: flag(data, "is_allow_down")?,
                gallery: self.gallery.clone(),
                post: self.id,
            };
            movie.form_value()?;
            return Ok(ContentBlock::ExistingMovie(movie));
        }
        if numbered_marker(marker, "Dc_App_Ai_")?.is_some() {
            let &(data, image) = attachments
                .ai_images
                .get(&index)
                .ok_or(Error::Protocol("missing AI image metadata"))?;
            if image.trim().is_empty() {
                return Err(Error::Protocol("AI image reference is missing"));
            }
            return Ok(ContentBlock::AiImage(AiImage {
                image: image.into(),
                hide_prompt: flag(data, "hide_prompt")?,
                content_image: nonempty(data, "ct_img_url"),
            }));
        }
        if let Some(id) = numbered_marker(marker, "Dc_App_zzal_")? {
            return Ok(ContentBlock::AutoImage(id));
        }
        Err(Error::Protocol(
            "editing this media block requires explicit replacement",
        ))
    }
}

fn block_index(key: &str) -> Result<Option<u64>> {
    let digits = if let Some(index) = key.strip_prefix("memo_block_") {
        index
    } else if let Some(index) = key
        .strip_prefix("memo_block[")
        .and_then(|value| value.strip_suffix(']'))
    {
        index
    } else if !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_digit()) {
        key
    } else if key.starts_with("memo_block") {
        return Err(Error::Protocol("invalid edit block index"));
    } else {
        return Ok(None);
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Error::Protocol("invalid edit block index"));
    }
    digits
        .parse()
        .map(Some)
        .map_err(|_| Error::Protocol("invalid edit block index"))
}

fn numbered_marker(marker: &str, prefix: &str) -> Result<Option<u64>> {
    marker
        .strip_prefix(prefix)
        .map(|value| {
            if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(Error::Protocol("invalid media marker"));
            }
            value
                .parse()
                .map_err(|_| Error::Protocol("invalid media marker"))
        })
        .transpose()
}

type Index<'a> = BTreeMap<u64, (&'a Metadata, &'a str)>;

struct Attachments<'a> {
    files: Index<'a>,
    movies: Index<'a>,
    polls: Index<'a>,
    unkeyed_poll: Option<&'a Metadata>,
    ai_polls: Index<'a>,
    ai_images: Index<'a>,
}

impl<'a> Attachments<'a> {
    fn new(info: &'a EditPostInfo, replaced: &BTreeMap<u64, ContentBlock>) -> Result<Self> {
        let polls = index_records(&info.poll, replaced)?;
        let unkeyed_poll = match info.poll.as_slice() {
            [only] if only.keys().all(|key| matches!(block_index(key), Ok(None))) => Some(only),
            _ => None,
        };
        Ok(Self {
            files: index_records(&info.file, replaced)?,
            movies: index_records(&info.movie, replaced)?,
            polls,
            unkeyed_poll,
            ai_polls: index_records(&info.aivote, replaced)?,
            ai_images: index_records(&info.ai_images, replaced)?,
        })
    }
}

fn index_records<'a>(
    records: &'a [Metadata],
    replaced: &BTreeMap<u64, ContentBlock>,
) -> Result<Index<'a>> {
    let mut index = BTreeMap::new();
    for record in records {
        for (key, value) in record {
            if let Some(position) = block_index(key)? {
                if replaced.contains_key(&position) {
                    continue;
                }
                if index.insert(position, (record, value.as_str())).is_some() {
                    return Err(Error::Protocol("ambiguous media metadata"));
                }
            }
        }
    }
    Ok(index)
}

fn required<'a>(data: &'a Metadata, key: &str) -> Result<&'a str> {
    data.get(key)
        .map(String::as_str)
        .filter(|value| !value.is_empty())
        .ok_or(Error::Protocol("required media metadata is missing"))
}

fn decoded(data: &Metadata, key: &str) -> String {
    data.get(key)
        .map(|value| decode_html_entities(value))
        .unwrap_or_default()
}

fn nonempty(data: &Metadata, key: &str) -> Option<String> {
    data.get(key).filter(|value| !value.is_empty()).cloned()
}

fn flag(data: &Metadata, key: &str) -> Result<bool> {
    super::wire::boolean(serde_json::Value::String(
        data.get(key).cloned().unwrap_or_default(),
    ))
    .map_err(|_| Error::Protocol("invalid media flag"))
}

fn restore_dccon(value: &str, ids: &str, big: bool) -> Result<ContentBlock> {
    let ids: Vec<u64> = ids
        .split("|dccon|")
        .take(3)
        .map(|id| {
            id.parse::<u64>()
                .ok()
                .filter(|id| *id > 0)
                .ok_or(Error::Protocol("invalid dccon identifier"))
        })
        .collect::<Result<_>>()?;
    let mut html = decode_html_entities(value);
    if !html.trim_start().starts_with('<') {
        let mut images = String::new();
        let mut urls = html.split("|dccon|");
        for _ in &ids {
            let src = urls
                .next()
                .filter(|url| !url.trim().is_empty())
                .ok_or(Error::Protocol("missing dccon image URL"))?;
            let url = if src.starts_with("//") {
                format!("https:{src}")
            } else {
                src.to_owned()
            };
            let url =
                crate::Url::parse(&url).map_err(|_| Error::Protocol("invalid dccon image URL"))?;
            if !matches!(url.scheme(), "http" | "https") {
                return Err(Error::Protocol("invalid dccon image URL"));
            }
            let src = url.as_str().replace('&', "&amp;").replace('\'', "&#39;");
            images.push_str(&format!("<img src='{src}'"));
            if big {
                images.push_str(" class='bigdccon'");
            }
            images.push_str("/>");
        }
        if urls.next().is_some() {
            return Err(Error::Protocol("unexpected extra dccon image"));
        }
        html = images;
    }
    match ids.as_slice() {
        [detail_id] => Ok(ContentBlock::Dccon {
            html,
            detail_id: *detail_id,
        }),
        [first, second] => Ok(ContentBlock::DcconPair {
            html,
            detail_ids: [*first, *second],
        }),
        _ => Err(Error::Protocol("invalid dccon pair")),
    }
}
