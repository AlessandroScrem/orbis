use std::path::{Path, PathBuf};

/// Resolves a path under ORBIS_ASSETS_DIR (runtime or compile-time) or beside
/// the executable in a packaged distribution.
pub(crate) fn asset_path(path: impl AsRef<Path>) -> PathBuf {
    let executable = std::env::current_exe().expect("Failed to locate the Orbis executable");
    let executable_dir = executable
        .parent()
        .expect("Orbis executable has no parent directory");

    // 1. Controlla prima a runtime, poi a compile-time (da .cargo/config.toml)
    let env_assets_dir = std::env::var_os("ORBIS_ASSETS_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);

    // println!(
    //     "ORBIS_ASSETS_DIR: {:?}",
    //     std::env::var("ORBIS_ASSETS_DIR")
    // );

    let root = asset_root(env_assets_dir.as_deref(), executable_dir);

    static ASSET_ROOT_LOG: std::sync::Once = std::sync::Once::new();
    ASSET_ROOT_LOG.call_once(|| {
        log::info!("Using asset directory: {}", root.display());
    });

    root.join(path)
}

fn asset_root(assets_dir: Option<&Path>, executable_dir: &Path) -> PathBuf {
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

    let workspace_root = asset_root(Some(&workspace_assets_dir), &executable_dir);
    let distribution_root = asset_root(None, &executable_dir);

    assert_eq!(workspace_root.join(relative), workspace_asset);
    assert_eq!(distribution_root.join(relative), packaged_asset);
}

}
