use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum AssetReferenceError {
    AbsolutePath,
    ParentDirectoryTraversal,
}

impl std::error::Error for AssetReferenceError {}

#[derive(Debug, Serialize)]
pub struct AssetReference {
    path: String,
}

impl<'de> Deserialize<'de> for AssetReference {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct AssetReferenceData {
            path: String,
        }

        let data = AssetReferenceData::deserialize(deserializer)?;

        Self::new(data.path).map_err(serde::de::Error::custom)
    }
}

impl fmt::Display for AssetReferenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AbsolutePath => write!(f, "asset path must be relative"),
            Self::ParentDirectoryTraversal => {
                write!(f, "asset path must not traverse parent directories")
            }
        }
    }
}

impl AssetReference {
    pub fn new(path: impl Into<String>) -> Result<Self, AssetReferenceError> {
        let path = path.into();

        let bytes = path.as_bytes();
        let has_windows_drive =
            bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';

        if path.starts_with('/') || path.starts_with('\\') || has_windows_drive {
            return Err(AssetReferenceError::AbsolutePath);
        }

        if path.split(['/', '\\']).any(|component| component == "..") {
            return Err(AssetReferenceError::ParentDirectoryTraversal);
        }

        Ok(Self { path })
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}
