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
mod ui;

pub use assets::{AssetStore, MaterialId, TextureId};
pub use engine::{Application, EngineRequestSink};
pub use ui::UiFrontend;
pub use ui::UiTextures;

pub use bounding_box::BoundingBox;

pub(crate) mod prelude {
    pub use log::{debug, error, info, trace, warn};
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

    pub fn resume<W>(
        &mut self,
        window: std::sync::Arc<W>,
        window_size: (u32, u32),
        hidpi_factor: f64,
    ) -> Option<(imgui::Context, String)>
    where
        W: raw_window_handle::HasWindowHandle
            + raw_window_handle::HasDisplayHandle
            + Send
            + Sync
            + 'static,
    {
        self.inner.resume(window, window_size, hidpi_factor)
    }

    pub fn handle_platform_message(&mut self, event: engine::PlatformEvent) {
        self.inner.handle_platform_message(event);
    }

    pub fn handle_input_event(&mut self, event: input::InputEvent, capture_mouse: bool) {
        self.inner.handle_input_event(event, capture_mouse);
    }

    pub fn tick<F: UiFrontend + ?Sized>(
        &mut self,
        minimized: bool,
        frontend: &mut F,
    ) -> Option<String> {
        self.inner.tick(minimized, frontend)
    }

    pub fn should_exit(&self) -> bool {
        self.inner
            .runtime
            .as_ref()
            .is_some_and(|runtime| runtime.wait_for_exit)
    }
}

/// Resolves a path inside the engine crate's asset directory.
pub fn asset_path(path: impl AsRef<std::path::Path>) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(path)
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
        concat!(env!("CARGO_MANIFEST_DIR"), "/assets/", $path)
    };
}

#[macro_export]
macro_rules! project_path {
    ($path:expr) => {
        concat!(env!("CARGO_MANIFEST_DIR"), "/", $path)
    };
}

pub(crate) mod colors {
    pub const CYAN_COLOR: [f32; 3] = [0.0, 1.0, 1.0];
    pub const GREEN_COLOR: [f32; 3] = [0.2, 0.8, 0.3];
    pub const RED_COLOR: [f32; 3] = [0.8, 0.3, 0.2];
    pub const BLUE_COLOR: [f32; 3] = [0.2, 0.3, 0.8];
}
