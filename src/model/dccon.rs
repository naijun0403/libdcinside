use super::wire;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct Dccon {
    #[serde(default, deserialize_with = "wire::number")]
    pub package_idx: u64,
    #[serde(default, deserialize_with = "wire::number")]
    pub detail_idx: u64,
    #[serde(default, deserialize_with = "wire::text")]
    pub title: String,
    #[serde(default, rename = "img", deserialize_with = "wire::text")]
    pub image_url: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub memo: String,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct DcconList {
    #[serde(deserialize_with = "wire::list")]
    pub tab: Vec<Dccon>,
    #[serde(deserialize_with = "wire::list")]
    pub list: Vec<Vec<Dccon>>,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct DcconDetail {
    #[serde(deserialize_with = "wire::list")]
    pub info: Vec<DcconPackage>,
    #[serde(deserialize_with = "wire::list")]
    pub detail: Vec<Dccon>,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct DcconPackage {
    #[serde(deserialize_with = "wire::number")]
    pub package_idx: u64,
    #[serde(default, deserialize_with = "wire::text")]
    pub title: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub main_img: String,
    #[serde(default, deserialize_with = "wire::text")]
    pub description: String,
    #[serde(default, deserialize_with = "wire::number")]
    pub mandu: u64,
    #[serde(default, deserialize_with = "wire::boolean")]
    pub get_state: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(
    not(feature = "raw"),
    expect(
        dead_code,
        reason = "extra response fields are only read by raw API consumers"
    )
)]
pub struct DcconInsertion {
    #[serde(deserialize_with = "wire::boolean")]
    pub result: bool,
    pub img_tag: String,
}
