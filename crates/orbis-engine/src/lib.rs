mod app;
pub mod assets;
pub mod bounding_box;
mod camera;
mod ecs;
pub mod editor;
pub mod engine;
mod error;
mod globals;
mod gpu;
pub mod input;
pub mod math;
pub mod renderer;
mod scene;
mod test_utils;
mod timer;
mod timestep;
mod ui;
mod winit_bridge;

pub use app::App;
pub use assets::{AssetStore, MaterialId, TextureId};
pub use editor::EditorConnection;
pub use editor::EditorServiceChannels;
pub use engine::{Application, EngineRequest, EngineRequestSink, HasAssetStore, RuntimeApp};
pub use ui::UiFrontend;
pub use ui::UiTextures;
pub use ui::UiFrontendFactory;
pub use ecs::entity_id::EntityRawU64;

pub(crate) use bounding_box::BoundingBox;
pub(crate) use camera::Camera;
pub(crate) use globals::Globals;

pub(crate) mod prelude {
    pub use log::{debug, error, info, trace, warn};
}

pub struct Engine<A: RuntimeApp> {
    inner: winit_bridge::MyApplication<A>,
}

impl<A: RuntimeApp> Engine<A> {
    pub fn new_with_size(
        app: A,
        ui_factory: Box<dyn UiFrontendFactory>,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            inner: winit_bridge::MyApplication::new_with_size(
                app, ui_factory, width, height,
            ),
        }
    }

    pub fn run(self) -> Result<(), Box<dyn std::error::Error>> {
        self.inner.run()
    }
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
