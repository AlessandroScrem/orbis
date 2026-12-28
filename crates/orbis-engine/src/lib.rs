pub mod assets;
mod bounding_box;
pub mod engine;
mod error;
mod gpu;
pub mod input;
pub mod math;
pub mod renderer;
mod test_utils;
mod timer;
mod timestep;

pub use assets::{AssetStore, MaterialId, TextureId};
pub use engine::statistics::EngineUiSnapshot;
pub use engine::{Application, EngineRequestSink};
pub use orbis_ui::{
    UiCursor, UiEvent, UiFrameInfo, UiInput, UiInteraction, UiKey, UiModifiers, UiPointerButton,
    UiTextureId, UiTree,
};

pub use orbis_ui_wgpu::UiWgpuBackendFactory;

pub use bounding_box::BoundingBox;

pub(crate) mod prelude {
    pub use log::{debug, info, trace, warn};
}

pub struct Engine<A: Application> {
    inner: engine::core::Engine<A>,
}

impl<A: Application> Engine<A> {
    pub fn new(app: A) -> Self {
        Self {
            inner: engine::core::Engine::new(app),
        }
    }

    /// Creates an Engine that owns a toolkit-specific UI backend supplied by
    /// the platform/application integration layer.
    pub fn new_with_ui_backend_factory(app: A, factory: Box<dyn UiWgpuBackendFactory>) -> Self {
        Self {
            inner: engine::core::Engine::new_with_ui_backend_factory(app, factory),
        }
    }

    /// Returns the input/capture snapshot produced by the configured UI backend.
    pub fn ui_input(&self) -> Option<UiInput> {
        self.inner.ui_input()
    }

    /// Returns whether a toolkit-independent UI backend was injected.
    pub fn has_ui_backend(&self) -> bool {
        self.inner.has_ui_backend()
    }

    /// Forwards a toolkit-neutral event to the configured UI backend.
    pub fn handle_ui_event(&mut self, event: UiEvent) {
        self.inner.handle_ui_event(event);
    }

    /// Registers an Engine-owned WGPU texture with the UI backend.
    pub fn register_ui_texture(
        &mut self,
        texture: &std::sync::Arc<wgpu::Texture>,
        view: &std::sync::Arc<wgpu::TextureView>,
        extent: wgpu::Extent3d,
    ) -> Option<UiTextureId> {
        self.inner.register_ui_texture(texture, view, extent)
    }

    /// Updates a previously registered Engine-owned WGPU texture.
    pub fn update_ui_texture(
        &mut self,
        id: UiTextureId,
        texture: &std::sync::Arc<wgpu::Texture>,
        view: &std::sync::Arc<wgpu::TextureView>,
        extent: wgpu::Extent3d,
    ) -> bool {
        self.inner.update_ui_texture(id, texture, view, extent)
    }

    /// Removes a UI texture registration.
    pub fn unregister_ui_texture(&mut self, id: UiTextureId) -> bool {
        self.inner.unregister_ui_texture(id)
    }

    pub fn resume<W>(
        &mut self,
        window: std::sync::Arc<W>,
        window_size: (u32, u32),
    ) -> Option<String>
    where
        W: raw_window_handle::HasWindowHandle
            + raw_window_handle::HasDisplayHandle
            + Send
            + Sync
            + 'static,
    {
        self.inner.resume(window, window_size)
    }

    pub fn handle_platform_message(&mut self, event: engine::PlatformEvent) {
        self.inner.handle_platform_message(event);
    }

    pub fn handle_input_event(&mut self, event: input::InputEvent, capture_mouse: bool) {
        self.inner.handle_input_event(event, capture_mouse);
    }

    /// Runs a frame from an application-built UI tree.
    ///
    /// The Engine owns backend lifecycle and records the UI pass into the same WGPU frame.
    pub fn tick_ui_tree<F>(
        &mut self,
        minimized: bool,
        frame: UiFrameInfo,
        build: F,
    ) -> (Option<String>, Vec<UiInteraction>)
    where
        F: FnMut(&EngineUiSnapshot) -> (Option<u32>, UiTree),
    {
        self.inner.tick_ui_tree(minimized, frame, build)
    }

    /// Runs a frame from a declarative UI tree and returns semantic interactions.
    ///
    /// The caller applies returned actions and value changes to application state
    /// before constructing the next frame's tree.
    pub fn tick_ui_ir(
        &mut self,
        minimized: bool,
        frame: UiFrameInfo,
        tree: &UiTree,
    ) -> (Option<String>, Vec<UiInteraction>) {
        self.inner.tick_ui_ir(minimized, frame, tree)
    }

    pub fn should_exit(&self) -> bool {
        self.inner
            .runtime
            .as_ref()
            .is_some_and(|runtime| runtime.wait_for_exit)
    }
}

/// Resolves an asset under the single canonical assets directory.
pub fn asset_path(path: impl AsRef<std::path::Path>) -> std::path::PathBuf {
    let executable = std::env::current_exe()
        .expect("Failed to locate the Orbis executable");
    let executable_dir = executable
        .parent()
        .expect("Orbis executable has no parent directory");
    let workspace_dir = std::path::Path::new(env!("ORBIS_WORKSPACE_DIR"));

    asset_root(workspace_dir, executable_dir, cfg!(debug_assertions)).join(path)
}

fn asset_root(
    workspace_dir: &std::path::Path,
    executable_dir: &std::path::Path,
    debug_build: bool,
) -> std::path::PathBuf {
    if debug_build {
        return workspace_dir.join("assets");
    }

    // Cargo places development executables in target/debug or target/release.
    // In that layout, assets live in target/assets. A packaged executable
    // instead uses the assets directory beside the executable.
    match executable_dir.file_name().and_then(std::ffi::OsStr::to_str) {
        Some("debug" | "release") => executable_dir
            .parent()
            .expect("Cargo profile directory has no parent")
            .join("assets"),
        _ => executable_dir.join("assets"),
    }
}

/// Resolves a path relative to the engine crate directory.
pub fn project_path(path: impl AsRef<std::path::Path>) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

#[macro_export]
macro_rules! impl_debug_drop {
    ($t:ty) => {
        impl Drop for $t {
            fn drop(&mut self) {
                log::info!("Dropped {}", std::any::type_name::<Self>());
            }
        }
    };
}

#[macro_export]
macro_rules! asset_bytes {
    ($path:expr) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/", $path))
    };
}

#[macro_export]
macro_rules! asset_path {
    ($path:expr) => {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/", $path)
    };
}

#[macro_export]
macro_rules! project_path {
    ($path:expr) => {
        concat!(env!("CARGO_MANIFEST_DIR"), "/", $path)
    };
}

#[cfg(test)]
mod asset_path_tests {
    use std::{
        fs,
        path::Path,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn resolves_assets_from_the_single_canonical_root() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "orbis-asset-path-{}-{unique}",
            std::process::id()
        ));
        let workspace_dir = root.join("workspace");
        let executable_dir = root.join("dist");
        let relative = Path::new("models/demo-cube.orbis.ron");
        let workspace_asset = workspace_dir.join("assets").join(relative);
        let packaged_asset = executable_dir.join("assets").join(relative);

        fs::create_dir_all(workspace_asset.parent().unwrap()).unwrap();
        fs::create_dir_all(packaged_asset.parent().unwrap()).unwrap();
        fs::write(&workspace_asset, "workspace").unwrap();
        fs::write(&packaged_asset, "package").unwrap();

        let debug_root = super::asset_root(&workspace_dir, &executable_dir.join("debug"), true);
        let release_root = super::asset_root(&workspace_dir, &executable_dir.join("release"), false);
        let distribution_root = super::asset_root(&workspace_dir, &executable_dir, false);

        assert_eq!(debug_root.join(relative), workspace_asset);
        assert_eq!(release_root.join(relative), executable_dir.join("assets").join(relative));
        assert_eq!(distribution_root.join(relative), packaged_asset);

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(debug_assertions)]
    #[test]
    fn resolves_runtime_ibl_source_from_workspace_assets() {
        let path = super::asset_path("core/Cannon_Exterior.hdr");
        assert!(path.is_file(), "IBL source asset not found: {}", path.display());
        assert!(path.starts_with(env!("ORBIS_WORKSPACE_DIR")));
    }
}

pub(crate) mod colors {
    pub const CYAN_COLOR: [f32; 3] = [0.0, 1.0, 1.0];
    pub const GREEN_COLOR: [f32; 3] = [0.2, 0.8, 0.3];
    pub const RED_COLOR: [f32; 3] = [0.8, 0.3, 0.2];
    pub const BLUE_COLOR: [f32; 3] = [0.2, 0.3, 0.8];
}
