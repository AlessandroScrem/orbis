use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct RecentFile {
    pub name: String,
    pub path: String,
}

impl From<PathBuf> for RecentFile {
    fn from(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_owned();

        let path = normalize_recent_path(&path);

        Self {
            name,
            path: path.to_string_lossy().into_owned(),
        }
    }
}

impl RecentFile {
    pub fn resolved_path(&self) -> PathBuf {
        let path = PathBuf::from(self.path.replace('\\\\', "/"));

        if path.is_absolute() {
            path
        } else if let Ok(asset_path) = path.strip_prefix("assets") {
            // Compatibility with settings written before recent paths became
            // relative to the asset root.
            orbis_engine::asset_path(asset_path)
        } else if path.starts_with("..") {
            // External files from legacy settings were stored relative to the
            // executable directory.
            executable_dir().join(path)
        } else {
            orbis_engine::asset_path(path)
        }
    }
}

#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Settings {
    pub recent_files: Vec<RecentFile>,
}

impl Settings {
    const MAX_RECENT: usize = 5;

    fn file_path() -> PathBuf {
        orbis_engine::asset_path("settings.json")
    }

    pub fn load() -> Self {
        let path = Self::file_path();
        let (data, loaded_from_legacy_path) = match fs::read_to_string(&path) {
            Ok(data) => (data, false),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let legacy_path = executable_dir().join("settings.json");
                match fs::read_to_string(&legacy_path) {
                    Ok(data) => {
                        log::info!(
                            "Migrating settings from '{}' to '{}'",
                            legacy_path.display(),
                            path.display()
                        );
                        (data, true)
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        return Self::default();
                    }
                    Err(error) => {
                        log::warn!(
                            "Failed to read legacy settings '{}': {error}",
                            legacy_path.display()
                        );
                        return Self::default();
                    }
                }
            }
            Err(error) => {
                log::warn!("Failed to read settings '{}': {error}", path.display());
                return Self::default();
            }
        };

        let mut settings = match serde_json::from_str::<Self>(&data) {
            Ok(settings) => settings,
            Err(error) => {
                log::warn!("Failed to parse settings '{}': {error}", path.display());
                return Self::default();
            }
        };

        let mut migrated = loaded_from_legacy_path;
        for recent in &mut settings.recent_files {
            let stored_path = PathBuf::from(recent.path.replace('\\\\', "/"));
            let resolved_path = resolve_stored_recent_path(&stored_path, loaded_from_legacy_path);
            let normalized_path = normalize_recent_path(&resolved_path);
            if normalized_path != stored_path {
                recent.path = normalized_path.to_string_lossy().into_owned();
                migrated = true;
            }
        }

        let previous_count = settings.recent_files.len();
        let mut seen = std::collections::HashSet::new();
        settings
            .recent_files
            .retain(|recent| seen.insert(recent.path.clone()));
        migrated |= settings.recent_files.len() != previous_count;

        if migrated {
            log::info!("Migrated recent-file paths to paths relative to the assets directory");
            if let Err(error) = settings.save() {
                log::warn!("Failed to save migrated settings: {error}");
            }
        }

        settings
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::file_path();
        let data = serde_json::to_string_pretty(self).expect("Failed to serialize settings");

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        if let Err(error) = fs::write(&path, data) {
            log::warn!("Failed to save settings '{}': {error}", path.display());
            return Err(error);
        }

        log::debug!(
            "Saved {} recent files to '{}'",
            self.recent_files.len(),
            path.display()
        );

        Ok(())
    }

    pub fn add_recent_file(&mut self, file: RecentFile) {
        self.recent_files.retain(|f| f.path != file.path);

        self.recent_files.insert(0, file);

        self.recent_files.truncate(Self::MAX_RECENT);
    }
}

fn executable_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn resolve_stored_recent_path(path: &Path, legacy_settings: bool) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(asset_path) = path.strip_prefix("assets") {
        orbis_engine::asset_path(asset_path)
    } else if legacy_settings || path.starts_with("..") {
        executable_dir().join(path)
    } else {
        // New format: relative to the canonical assets directory.
        orbis_engine::asset_path(path)
    }
}

fn normalize_recent_path(path: &Path) -> PathBuf {
    let absolute_path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|current_dir| current_dir.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    let absolute_path = fs::canonicalize(&absolute_path).unwrap_or(absolute_path);

    let asset_root = orbis_engine::asset_path("");
    let asset_root = fs::canonicalize(&asset_root).unwrap_or(asset_root);

    if let Ok(relative) = absolute_path.strip_prefix(&asset_root) {
        relative.to_path_buf()
    } else {
        // Keep external files absolute to avoid ambiguity with asset-relative
        // paths (for example, an external file beside the executable).
        absolute_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_file_uses_engine_asset_root() {
        assert_eq!(
            Settings::file_path(),
            orbis_engine::asset_path("settings.json")
        );
    }

    #[test]
    fn recent_asset_path_is_relative_to_asset_root() {
        let path = orbis_engine::asset_path("scenes/scene.json");
        assert_eq!(
            normalize_recent_path(&path),
            PathBuf::from("scenes").join("scene.json")
        );
    }

    #[test]
    fn legacy_recent_asset_path_resolves_from_asset_root() {
        let recent = RecentFile {
            name: "scene.json".into(),
            path: "assets\\scenes\\scene.json".into(),
        };

        assert_eq!(
            recent.resolved_path(),
            orbis_engine::asset_path("scenes/scene.json")
        );
    }

    #[test]
    fn new_recent_asset_path_resolves_from_asset_root() {
        let recent = RecentFile {
            name: "scene.json".into(),
            path: "scenes\\scene.json".into(),
        };

        assert_eq!(
            recent.resolved_path(),
            orbis_engine::asset_path("scenes/scene.json")
        );
    }
}
