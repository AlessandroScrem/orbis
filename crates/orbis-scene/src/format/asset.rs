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


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_reference_accepts_relative_path_and_preserves_it_after_roundtrip() {
        let reference = AssetReference::new("models/cube").unwrap();

        let serialized = ron::to_string(&reference).unwrap();
        let deserialized: AssetReference = ron::from_str(&serialized).unwrap();

        assert_eq!(deserialized.path(), "models/cube");
    }

    #[test]
    fn asset_reference_rejects_absolute_paths() {
        for path in ["C:/models/cube", "/models/cube", r"\\server\share\cube"] {
            assert!(matches!(
                AssetReference::new(path),
                Err(AssetReferenceError::AbsolutePath)
            ));
        }
    }

    #[test]
    fn asset_reference_rejects_parent_directory_traversal() {
        for path in ["../outside", "assets/../outside", r"assets\..\outside"] {
            assert!(matches!(
                AssetReference::new(path),
                Err(AssetReferenceError::ParentDirectoryTraversal)
            ));
        }
    }

    #[test]
    fn asset_reference_rejects_invalid_paths_after_deserialization() {
        for serialized in [
            r#"AssetReference(path:"C:/models/cube")"#,
            r#"AssetReference(path:"\\server\share\cube")"#,
            r#"AssetReferenceData(path:"../outside")"#,
        ] {
            let result: Result<AssetReference, _> = ron::from_str(serialized);
            assert!(result.is_err());
        }
    }

    #[test]
    fn asset_reference_accepts_filename_containing_double_dots() {
        assert!(AssetReference::new("assets/model..backup").is_ok());
    }
}
