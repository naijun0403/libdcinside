use crate::{Error, Result};
use serde::{Deserialize, Deserializer, Serialize};
use std::{
    fmt,
    num::{NonZeroU32, NonZeroU64},
    str::FromStr,
};

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct GalleryId(String);

impl GalleryId {
    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        let unprefixed = value
            .strip_prefix("mi$")
            .or_else(|| value.strip_prefix("pr$"))
            .unwrap_or(&value);
        if unprefixed.is_empty()
            || !unprefixed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(Error::InvalidInput {
                field: "gallery id",
                reason: "expected ASCII letters, digits or underscores",
            });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn unprefixed(&self) -> &str {
        self.0
            .strip_prefix("mi$")
            .or_else(|| self.0.strip_prefix("pr$"))
            .unwrap_or(&self.0)
    }
}

impl AsRef<str> for GalleryId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for GalleryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for GalleryId {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self> {
        Self::new(value)
    }
}

impl<'de> Deserialize<'de> for GalleryId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        Self::new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

macro_rules! positive_id {
    ($name:ident, $inner:ty, $nonzero:ty, $field:literal) => {
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name($nonzero);

        impl $name {
            pub fn new(value: $inner) -> Result<Self> {
                <$nonzero>::new(value).map(Self).ok_or(Error::InvalidInput {
                    field: $field,
                    reason: "must be greater than zero",
                })
            }
            pub const fn get(self) -> $inner {
                self.0.get()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl TryFrom<$inner> for $name {
            type Error = Error;
            fn try_from(value: $inner) -> Result<Self> {
                Self::new(value)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(
                deserializer: D,
            ) -> std::result::Result<Self, D::Error> {
                let number = crate::model::wire::number(deserializer)?;
                let value = <$inner>::try_from(number).map_err(serde::de::Error::custom)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

positive_id!(PostId, u64, NonZeroU64, "post id");
positive_id!(CommentId, u64, NonZeroU64, "comment id");
positive_id!(Page, u32, NonZeroU32, "page");

impl Page {
    pub const FIRST: Self = Self(NonZeroU32::MIN);
}
impl Default for Page {
    fn default() -> Self {
        Self::FIRST
    }
}
