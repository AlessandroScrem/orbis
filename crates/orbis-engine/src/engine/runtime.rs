use super::EngineRequest;
use super::gpu_sync::TextureLoadService;
use crate::assets::AssetStore;
use crate::assets::{IblId, TextureId};
use crate::engine::core::EngineRequestQueue;
use crate::engine::frame_preparation;
use crate::engine::picking::PickingService;
use crate::engine::presentation;
use crate::engine::readback::{QueryResult, ReadbackManager};
use crate::engine::ui_statistics::UiStatistics;
use crate::gpu::pipeline_manager::PipelineManager;
use crate::gpu::{
    GpuCache, GpuContext, GpuManager, GpuMaterialCache, GpuMeshCache, GpuSurface, GpuTextureCache,
    IblManager, ShadowManager,
};
use crate::input::{Input, InputFrame};
use crate::prelude::info;
use crate::renderer::ImguiRender;
use crate::renderer::scene_renderer::SceneRenderContext;
use crate::renderer::{MaterialPreviewRenderer, RenderFrameInput, SceneRenderer};
use crate::ui::{UiFrontend, UiFrontendFactory, UiTextures};
use crate::winit_bridge::WindowHandle;
use winit::event::Event;

pub(crate) enum RuntimeApplicationEvent {
    CloseRequested,
}

pub(crate) struct Runtime {
    pub(crate) window: WindowHandle,
    pub gpu_context: GpuContext,
    pub gpu_surface: GpuSurface,
    pub gpu_cache: GpuCache,
    pub gpu_manager: GpuManager,
    pub ibl_manager: IblManager,
    pub pipeline_manager: PipelineManager,
    pub shadow_manager: ShadowManager,
    readback: ReadbackManager,
    picking: PickingService,
    pub input: Input,
    pub scene_renderer: SceneRenderer,
    pub material_preview_renderer: MaterialPreviewRenderer,
    pub imgui_render: ImguiRender,
    pub hdr_vec: Vec<(TextureId, IblId)>,
    active_ibl_id: Option<IblId>,
    pub(crate) wait_for_exit: bool,
    texture_loader: TextureLoadService,
    ui_statistics: UiStatistics,
}

impl Runtime {
    pub(crate) fn new(window: WindowHandle, ui_factory: &mut dyn UiFrontendFactory) -> (Self, Box<dyn UiFrontend>) {
        let mut imgui_context = imgui::Context::create();
        let gpu_context = GpuContext::default();
        let gpu_surface = GpuSurface::new(
            gpu_context.adapter(),
            gpu_context.instance(),
            window.clone(),
        );
        let mut imgui_render = ImguiRender::new(
            &gpu_context.device,
            &gpu_context.queue,
            &window,
            &mut imgui_context,
            gpu_surface.get_config().format,
        );
        let gpu_cache = GpuCache {
            textures: GpuTextureCache::new(&gpu_context.as_ref()),
            material: GpuMaterialCache::default(),
            mesh: GpuMeshCache::default(),
        };
        let (width, height) = (
            gpu_surface.get_config().width,
            gpu_surface.get_config().height,
        );
        let gpu_manager = GpuManager::new(&gpu_context.as_ref(), width, height);
        let shadow_manager = ShadowManager::new(&gpu_context.as_ref());
        imgui_render.registry.add(
            &mut imgui_render.renderer,
            &gpu_context.device,
            shadow_manager.get_rgba_id(),
            shadow_manager.get_rgba(),
        );
        let ibl_manager = IblManager::new(&gpu_context.as_ref());
        let pipeline_manager = PipelineManager::new(
            &gpu_context.device,
            &gpu_manager,
            gpu_surface.get_config().format,
        );
        let scene_renderer = SceneRenderer::new();
        let ui_frontend = ui_factory.create(&window, imgui_context, gpu_context.get_adapter_string());
        let runtime = Self {
            window: window.clone(),
            input: Input::new(),
            scene_renderer,
            material_preview_renderer: MaterialPreviewRenderer::new(&gpu_context.device),
            imgui_render,
            gpu_context,
            gpu_surface,
            gpu_cache,
            gpu_manager,
            ibl_manager,
            pipeline_manager,
            shadow_manager,
            hdr_vec: Vec::new(),
            active_ibl_id: None,
            wait_for_exit: false,
            readback: ReadbackManager::default(),
            picking: PickingService,
            texture_loader: TextureLoadService::new(),
            ui_statistics: UiStatistics::default(),
        };
        (runtime, ui_frontend)
    }

    /// Updates engine input only when the application UI does not capture the mouse.
    pub(crate) fn handle_platform_event(&mut self, event: &Event<()>, capture_mouse: bool) {
        if !capture_mouse { self.input.update_events(event); }
    }

    pub(crate) fn handle_input(&mut self) -> InputFrame {
        let entity_id_texture = self
            .gpu_manager
            .get_framebuffer_texture(crate::gpu::FramebufferKind::EntityId);
        let mut input_frame: InputFrame = self.input.frame();
        self.picking.handle_input(
            &mut self.readback,
            &self.input,
            &self.gpu_context.as_ref(),
            entity_id_texture,
            |result| match result {
                QueryResult::Pick(entity) => input_frame.hovered = Some(entity),
                QueryResult::Selection(entities) => input_frame.selection = Some(entities),
            },
        );
        self.input.clear();
        input_frame
    }

    pub(crate) fn handle_runtime_events(
        &mut self,
        requests: &mut EngineRequestQueue,
        mut dispatch_application_event: impl FnMut(RuntimeApplicationEvent),
    ) -> Option<String> {
        let mut window_title = None;
        for event in requests.drain_engine_requests() {
            match event {
                EngineRequest::CloseRequested => {
                    dispatch_application_event(RuntimeApplicationEvent::CloseRequested);
                    self.wait_for_exit = true;
                }
                EngineRequest::SetWindowTitle(title) => {
                    window_title = Some(title);
                    info!("Set window title");
                }
                EngineRequest::UpdateIblMaps(id) => {
                    self.active_ibl_id = Some(id);
                    self.material_preview_renderer.invalidate_environment();
                    self.gpu_manager.replace_pbrmap_skybox_bindgroup(
                        self.ibl_manager.get(&id),
                        &self.shadow_manager,
                        &self.gpu_context.device,
                    );
                }
                EngineRequest::ClearIblMaps => {
                    self.material_preview_renderer.invalidate_environment();
                    self.gpu_manager
                        .clear_ibl_bindgroups(&self.gpu_context.as_ref());
                }
                EngineRequest::ReadbackSelection(pos, size) => {
                    PickingService::request_selection(
                        &mut self.readback,
                        &self.gpu_context.as_ref(),
                        self.gpu_manager
                            .get_framebuffer_texture(crate::gpu::FramebufferKind::EntityId),
                        pos,
                        size,
                    );
                }
            }
        }
        window_title
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        presentation::resize(
            &self.gpu_context,
            &mut self.gpu_surface,
            &mut self.gpu_manager,
            width,
            height,
        );
        self.refresh_pbrmap_bindgroup();
    }

    fn refresh_pbrmap_bindgroup(&mut self) {
        if let Some(id) = &self.active_ibl_id {
            self.gpu_manager.replace_pbrmap_skybox_bindgroup(
                self.ibl_manager.get(id),
                &self.shadow_manager,
                &self.gpu_context.device,
            );
        }
    }

    pub(crate) fn sync_gpu_assets(&mut self, asset_store: &mut AssetStore, requests: &mut EngineRequestQueue) -> Vec<IblId> {
        super::gpu_sync::sync_gpu_assets(
            asset_store,
            requests,
            &self.gpu_context,
            &mut self.gpu_cache,
            &mut self.texture_loader,
            &mut self.gpu_manager,
            &mut self.ibl_manager,
            &mut self.imgui_render,
            &mut self.hdr_vec,
            &mut self.material_preview_renderer,
        )
    }

    pub(crate) fn update_ui(&mut self, asset_store: &AssetStore) -> (crate::engine::statistics::EngineFrameStatistics, crate::engine::statistics::EngineResourceStatistics) {
        let (statistics, resources) = self.ui_statistics.update(
            &self.scene_renderer, asset_store, &self.gpu_cache, &self.shadow_manager, &self.ibl_manager,
        );
        (statistics, resources)
    }

    pub(crate) fn ui_textures(&self) -> UiTextures {
        self.imgui_render.registry.ui_textures(
            self.shadow_manager.get_rgba_id(),
            self.material_preview_renderer.texture_key(),
        )
    }

    pub(crate) fn set_material_preview(&mut self, material: Option<crate::MaterialId>) {
        self.material_preview_renderer.set_material(material);
    }

    pub(crate) fn render(&mut self, render_input: RenderFrameInput<'_>, asset_store: &AssetStore, draw_data: &imgui::DrawData) {
        let mut encoder = self.gpu_context.create_encoder();
        if let Some(frame) = self.gpu_surface.get_frame() {
            let target = frame.texture.create_view(&Default::default());
            let frame_data = frame_preparation::prepare_frame_data(
                render_input,
                asset_store,
                &self.gpu_context,
                &self.gpu_surface,
                &self.gpu_cache,
                &self.gpu_manager,
            );
            let mut context = SceneRenderContext {
                gpu_context: &self.gpu_context,
                gpu_manager: &mut self.gpu_manager,
                shadow_manager: &self.shadow_manager,
                pipeline_manager: &self.pipeline_manager,
                gpu_cache: &self.gpu_cache,
            };
            self.scene_renderer
                .render(&mut context, &mut encoder, &target, &frame_data);

            if let Some(preview_texture) = self.material_preview_renderer.render(
                &mut encoder,
                &self.gpu_context,
                &self.gpu_manager,
                &self.gpu_cache,
                &self.pipeline_manager,
            ) {
                self.imgui_render.registry.add(
                    &mut self.imgui_render.renderer,
                    &self.gpu_context.device,
                    self.material_preview_renderer.texture_key(),
                    &preview_texture,
                );
            }

            self.imgui_render.render(
                draw_data,
                &mut encoder,
                &target,
                &self.gpu_context.device,
                &self.gpu_context.queue,
            );
            self.gpu_context.queue.submit([encoder.finish()]);
            frame.present();
        }
    }
}
