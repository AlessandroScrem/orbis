use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Resolves a path under ORBIS_ASSETS_DIR (runtime or compile-time) or beside
/// the executable in a packaged distribution.
pub(crate) fn asset_path(path: impl AsRef<Path>) -> PathBuf {
    asset_root().join(path)
}

/// Returns the asset directory, resolving its location only once per process.
fn asset_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();

    ROOT.get_or_init(|| {
        let executable = std::env::current_exe().expect("Failed to locate the Orbis executable");
        let executable_dir = executable
            .parent()
            .expect("Orbis executable has no parent directory");

        let env_assets_dir = std::env::var_os("ORBIS_ASSETS_DIR")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);

        let root = resolve_asset_root(env_assets_dir.as_deref(), executable_dir);
        log::info!("Using asset directory: {}", root.display());
        root
    })
}

fn resolve_asset_root(assets_dir: Option<&Path>, executable_dir: &Path) -> PathBuf {
    match assets_dir {
        Some(dir) => dir.to_path_buf(),
        None => executable_dir.join("assets"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn resolves_assets_from_the_single_canonical_root() {
        struct TempCleanup(PathBuf);

        impl Drop for TempCleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("orbis-asset-path-{}-{unique}", std::process::id()));
        let _cleanup = TempCleanup(root.clone());

        let workspace_assets_dir = root.join("workspace").join("assets");
        let executable_dir = root.join("dist");
        let relative = Path::new("models/demo-cube.orbis.ron");

        let workspace_asset = workspace_assets_dir.join(relative);
        let packaged_asset = executable_dir.join("assets").join(relative);

        std::fs::create_dir_all(workspace_asset.parent().unwrap()).unwrap();
        std::fs::create_dir_all(packaged_asset.parent().unwrap()).unwrap();
        std::fs::write(&workspace_asset, "workspace").unwrap();
        std::fs::write(&packaged_asset, "package").unwrap();

        let workspace_root = resolve_asset_root(Some(&workspace_assets_dir), &executable_dir);
        let distribution_root = resolve_asset_root(None, &executable_dir);

        assert_eq!(workspace_root.join(relative), workspace_asset);
        assert_eq!(distribution_root.join(relative), packaged_asset);
    }
}
