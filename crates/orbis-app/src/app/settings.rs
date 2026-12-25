use std::{fs, path::PathBuf};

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

        Self {
            name,
            path: path.to_string_lossy().into_owned(),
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
        std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(|parent| parent.join("settings.json")))
            .unwrap_or_else(|| PathBuf::from("settings.json"))
    }

    pub fn load() -> Self {
        let path = Self::file_path();

        match fs::read_to_string(&path) {
            Ok(data) => match serde_json::from_str(&data) {
                Ok(settings) => settings,
                Err(error) => {
                    log::warn!(
                        "Failed to parse settings '{}': {error}",
                        path.display()
                    );
                    Self::default()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                log::warn!("Failed to read settings '{}': {error}", path.display());
                Self::default()
            }
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::file_path();
        let data = serde_json::to_string_pretty(self).expect("Failed to serialize settings");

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
