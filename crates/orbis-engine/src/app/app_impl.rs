use super::{App, Application, HasAssetStore};
use crate::app::Settings;
use crate::app::application::AppRenderData;
use crate::app::domain::events::SelectionEvent::SelectIbl;
use crate::app::domain::events::{AssetEvent, DomainEvent, SceneEvent};
use crate::assets::AssetStore;
use crate::assets::TextureAsset;
use crate::assets::ibl_asset::IblAsset;
use crate::ecs::entity_id::EntityRawU64;
use crate::engine::core::EventBus;
use crate::prelude::*;
use crate::renderer::render_objects::RenderObjectId;
use crate::renderer::uniform::CameraFrame;

impl HasAssetStore for App {
    fn asset_store(&self) -> &AssetStore {
        &self.asset_store
    }

    fn asset_store_mut(&mut self) -> &mut AssetStore {
        &mut self.asset_store
    }
}
impl Application for App {
    fn init(&mut self, bus: &mut EventBus) {
        let timer = std::time::Instant::now();
        self.settings = Settings::load();
        crate::ecs::components::light::new(&mut self.current_scene.world);
        const HDRPATH: &str = crate::asset_path!("core/Cannon_Exterior.hdr");
        let hdr_texture_asset =
            TextureAsset::from_file(HDRPATH, crate::assets::texture_asset::TextureUsage::HDR16);
        let hdr_id = self.asset_store.create_texture(hdr_texture_asset);
        let ibl_id = self.asset_store.create_ibl(IblAsset::new(hdr_id, HDRPATH));
        self.asset_store.release(hdr_id.into());
        bus.send_domain(DomainEvent::Selection(SelectIbl(ibl_id)));
        debug!("App initialized in {} ms", timer.elapsed().as_millis());
    }

    fn on_update(&mut self, bus: &mut EventBus) {
        self.update_domain_event(bus);
        self.current_scene.update_scene(bus, &self.globals);
    }

    fn on_resize(&mut self, width: u32, height: u32) {
        self.camera
            .set_aspect(width.max(1) as f32 / height.max(1) as f32);
    }

    fn on_drop(&mut self, path: std::path::PathBuf, bus: &mut EventBus) {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("json") => bus.send_domain(DomainEvent::Scene(SceneEvent::Open(path))),
            Some("gltf") | Some("glb") => {
                bus.send_domain(DomainEvent::Assets(AssetEvent::LoadGltf(path)))
            }
            _ => {}
        }
    }

    fn render_data(&self) -> AppRenderData<'_> {
        AppRenderData {
            render_objects: &self.current_scene.render_objects,
            camera: CameraFrame {
                view_position: self.camera.get_position().to_homogeneous().into(),
                view: self.camera.get_view_mat().into(),
                projection: self.camera.get_projection_mat().into(),
            },
            selected: if self.selected.len() == 1 {
                self.selected.iter().next().copied().map(|entity| {
                    RenderObjectId(entity.as_raw_u64())
                })
            } else {
                None
            },
        }
    }

    fn on_close(&mut self) {
        let _ = self.settings.save();
        info!("Exit requested; App stopping");
    }
}
