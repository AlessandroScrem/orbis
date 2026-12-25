use super::RuntimeRequest;
use super::gpu_sync::TextureLoadService;
use crate::assets::AssetStore;
use crate::assets::{IblId, TextureId};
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
use crate::input::{Input, InputEvent, InputFrame};
use crate::renderer::scene_renderer::SceneRenderContext;
use crate::renderer::ui_texture::UiTexturePresenter;
use crate::renderer::{MaterialPreviewRenderer, RenderFrameInput, SceneRenderer};
use orbis_ui::{UiEvent, UiFrameInfo, UiInput, UiTextureId};
use orbis_ui_wgpu::UiWgpuBackend;
use orbis_ui_wgpu::UiWgpuBackendFactory;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

struct RegisteredUiTexture {
    id: UiTextureId,
    source_texture: Arc<wgpu::Texture>,
    source_view: Arc<wgpu::TextureView>,
    texture: Arc<wgpu::Texture>,
    view: Arc<wgpu::TextureView>,
}

pub(crate) struct Runtime {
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
    ui_backend: Option<Box<dyn UiWgpuBackend>>,
    ui_layout_initialized: bool,
    ui_texture_presenter: Option<UiTexturePresenter>,
    ui_asset_textures: HashMap<TextureId, RegisteredUiTexture>,
    ui_manual_textures: HashMap<UiTextureId, RegisteredUiTexture>,
    ui_shadow_map: Option<UiTextureId>,
    ui_material_preview: Option<RegisteredUiTexture>,
    pub hdr_vec: Vec<(TextureId, IblId)>,
    active_ibl_id: Option<IblId>,
    pub(crate) wait_for_exit: bool,
    texture_loader: TextureLoadService,
    ui_statistics: UiStatistics,
}

impl Runtime {
    pub(crate) fn new<W>(
        window: Arc<W>,
        window_size: (u32, u32),
        ui_backend_factory: Option<&dyn UiWgpuBackendFactory>,
    ) -> Self
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        let gpu_context = GpuContext::default();
        let gpu_surface = GpuSurface::new(
            gpu_context.adapter(),
            gpu_context.instance(),
            window,
            window_size,
        );
        let ui_backend = ui_backend_factory.map(|factory| {
            factory.create(
                &gpu_context.device,
                &gpu_context.queue,
                gpu_surface.get_config().format,
            )
        });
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
        let ibl_manager = IblManager::new(&gpu_context.as_ref());
        let pipeline_manager = PipelineManager::new(
            &gpu_context.device,
            &gpu_manager,
            gpu_surface.get_config().format,
        );
        let scene_renderer = SceneRenderer::new();
        Self {
            input: Input::new(),
            scene_renderer,
            material_preview_renderer: MaterialPreviewRenderer::new(&gpu_context.device),
            ui_texture_presenter: ui_backend
                .as_ref()
                .map(|_| UiTexturePresenter::new(&gpu_context.device)),
            ui_backend,
            ui_layout_initialized: false,
            ui_asset_textures: HashMap::new(),
            ui_manual_textures: HashMap::new(),
            ui_shadow_map: None,
            ui_material_preview: None,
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
        }
    }

    pub(crate) fn build_ui_ir(
        &mut self,
        frame: UiFrameInfo,
        tree: &orbis_ui::UiTree,
    ) -> Vec<orbis_ui::UiInteraction> {
        let Some(backend) = self.ui_backend.as_mut() else {
            return Vec::new();
        };

        backend.begin_frame(frame);
        if !self.ui_layout_initialized {
            orbis_ui::UiIrBackend::initialize(backend.as_mut(), tree, frame);
            self.ui_layout_initialized = true;
        }
        orbis_ui::UiIrBackend::render(backend.as_mut(), tree)
    }

    pub(crate) fn ui_input(&self) -> Option<UiInput> {
        self.ui_backend.as_ref().map(|backend| backend.input())
    }

    pub(crate) fn handle_ui_event(&mut self, event: UiEvent) {
        if let Some(backend) = self.ui_backend.as_mut() {
            backend.handle_event(event);
        }
    }

    pub(crate) fn register_ui_texture(
        &mut self,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<wgpu::TextureView>,
        extent: wgpu::Extent3d,
    ) -> Option<UiTextureId> {
        let (display_texture, display_view) = self.ui_texture_presenter.as_ref()?.present(
            &self.gpu_context.device,
            &self.gpu_context.queue,
            texture,
            view,
            extent,
            texture.format(),
        )?;
        let id = self.ui_backend.as_mut()?.register_texture(
            &self.gpu_context.device,
            &display_texture,
            &display_view,
            extent,
        )?;
        self.ui_manual_textures.insert(
            id,
            RegisteredUiTexture {
                id,
                source_texture: texture.clone(),
                source_view: view.clone(),
                texture: display_texture,
                view: display_view,
            },
        );
        Some(id)
    }

    pub(crate) fn update_ui_texture(
        &mut self,
        id: UiTextureId,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<wgpu::TextureView>,
        extent: wgpu::Extent3d,
    ) -> bool {
        if self.ui_manual_textures.get(&id).is_some_and(|registered| {
            Arc::ptr_eq(&registered.source_texture, texture)
                && Arc::ptr_eq(&registered.source_view, view)
        }) {
            return true;
        }

        let Some((display_texture, display_view)) =
            self.ui_texture_presenter.as_ref().and_then(|presenter| {
                presenter.present(
                    &self.gpu_context.device,
                    &self.gpu_context.queue,
                    texture,
                    view,
                    extent,
                    texture.format(),
                )
            })
        else {
            return false;
        };
        let Some(backend) = self.ui_backend.as_mut() else {
            return false;
        };
        if !backend.update_texture(
            &self.gpu_context.device,
            id,
            &display_texture,
            &display_view,
            extent,
        ) {
            return false;
        }
        let Some(registered) = self.ui_manual_textures.get_mut(&id) else {
            return false;
        };
        registered.source_texture = texture.clone();
        registered.source_view = view.clone();
        registered.texture = display_texture;
        registered.view = display_view;
        true
    }

    pub(crate) fn unregister_ui_texture(&mut self, id: UiTextureId) -> bool {
        self.ui_manual_textures.remove(&id);
        self.ui_backend
            .as_mut()
            .is_some_and(|backend| backend.unregister_texture(id))
    }

    /// Updates engine input only when the application UI does not capture the mouse.
    pub(crate) fn handle_input_event(&mut self, event: InputEvent, capture_mouse: bool) {
        // Once the engine receives a press, keep the gesture alive until its
        // release even if the pointer crosses an interactive UI window.
        let continuing_gesture = match event {
            InputEvent::MouseMotion(_) => [
                crate::input::MouseButton::Left,
                crate::input::MouseButton::Right,
                crate::input::MouseButton::Middle,
            ]
            .into_iter()
            .any(|button| self.input.is_mouse_button_down(button)),
            InputEvent::MouseButton {
                button,
                pressed: false,
            } => self.input.is_mouse_button_down(button),
            InputEvent::Key {
                key,
                pressed: false,
            } => self.input.is_key_down(key),
            _ => false,
        };
        if !capture_mouse || continuing_gesture {
            self.input.update_event(event);
        }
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

    pub(crate) fn handle_runtime_requests(
        &mut self,
        requests: impl IntoIterator<Item = RuntimeRequest>,
    ) {
        for request in requests {
            match request {
                RuntimeRequest::UpdateIblMaps(id) => {
                    self.active_ibl_id = Some(id);
                    self.material_preview_renderer.invalidate_environment();
                    self.gpu_manager.replace_pbrmap_skybox_bindgroup(
                        self.ibl_manager.get(&id),
                        &self.shadow_manager,
                        &self.gpu_context.device,
                    );
                }
                RuntimeRequest::ClearIblMaps => {
                    self.active_ibl_id = None;
                    self.material_preview_renderer.invalidate_environment();
                    self.gpu_manager
                        .clear_ibl_bindgroups(&self.gpu_context.as_ref());
                }
                RuntimeRequest::ReadbackSelection(pos, size) => {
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

    pub(crate) fn sync_gpu_assets(
        &mut self,
        asset_store: &mut AssetStore,
        requests: &mut Vec<RuntimeRequest>,
    ) {
        super::gpu_sync::sync_gpu_assets(
            asset_store,
            requests,
            &self.gpu_context,
            &mut self.gpu_cache,
            &mut self.texture_loader,
            &mut self.gpu_manager,
            &mut self.ibl_manager,
            &mut self.hdr_vec,
            &mut self.material_preview_renderer,
        );
    }

    pub(crate) fn update_ui(
        &mut self,
        asset_store: &AssetStore,
    ) -> crate::engine::statistics::EngineUiSnapshot {
        self.sync_ui_textures();
        let (frame, resources) = self.ui_statistics.update(
            &self.scene_renderer,
            asset_store,
            &self.gpu_cache,
            &self.shadow_manager,
            &self.ibl_manager,
        );
        crate::engine::statistics::EngineUiSnapshot {
            frame,
            resources,
            textures: self
                .ui_asset_textures
                .iter()
                .map(|(id, registered)| (id.raw(), registered.id))
                .collect(),
            shadow_map: self.ui_shadow_map,
            material_preview: self.ui_material_preview.as_ref().map(|texture| texture.id),
        }
    }

    fn sync_ui_textures(&mut self) {
        let Some(backend) = self.ui_backend.as_mut() else {
            self.ui_asset_textures.clear();
            self.ui_shadow_map = None;
            self.ui_material_preview = None;
            return;
        };
        let Some(presenter) = self.ui_texture_presenter.as_ref() else {
            return;
        };

        let available: Vec<_> = self
            .gpu_cache
            .textures
            .iter()
            .map(|(id, texture)| {
                (
                    id,
                    texture.inner.clone(),
                    texture.view.clone(),
                    texture.extent,
                )
            })
            .collect();
        let desired: HashSet<_> = available.iter().map(|(id, ..)| *id).collect();

        let removed: Vec<_> = self
            .ui_asset_textures
            .keys()
            .filter(|id| !desired.contains(id))
            .copied()
            .collect();
        for id in removed {
            if let Some(registered) = self.ui_asset_textures.remove(&id) {
                backend.unregister_texture(registered.id);
            }
        }

        for (asset_id, source_texture, source_view, extent) in available {
            if self
                .ui_asset_textures
                .get(&asset_id)
                .is_some_and(|registered| {
                    Arc::ptr_eq(&registered.source_texture, &source_texture)
                        && Arc::ptr_eq(&registered.source_view, &source_view)
                })
            {
                continue;
            }

            let Some((texture, view)) = presenter.present(
                &self.gpu_context.device,
                &self.gpu_context.queue,
                &source_texture,
                &source_view,
                extent,
                source_texture.format(),
            ) else {
                if let Some(registered) = self.ui_asset_textures.remove(&asset_id) {
                    backend.unregister_texture(registered.id);
                }
                continue;
            };

            if let Some(registered) = self.ui_asset_textures.get_mut(&asset_id)
                && backend.update_texture(
                    &self.gpu_context.device,
                    registered.id,
                    &texture,
                    &view,
                    extent,
                )
            {
                registered.source_texture = source_texture;
                registered.source_view = source_view;
                registered.texture = texture;
                registered.view = view;
                continue;
            }

            if let Some(registered) = self.ui_asset_textures.remove(&asset_id) {
                backend.unregister_texture(registered.id);
            }

            if let Some(id) =
                backend.register_texture(&self.gpu_context.device, &texture, &view, extent)
            {
                self.ui_asset_textures.insert(
                    asset_id,
                    RegisteredUiTexture {
                        id,
                        source_texture,
                        source_view,
                        texture,
                        view,
                    },
                );
            }
        }

        if self.ui_shadow_map.is_none() {
            let texture = self.shadow_manager.get_rgba();
            self.ui_shadow_map = backend.register_texture(
                &self.gpu_context.device,
                &texture.inner,
                &texture.view,
                texture.extent,
            );
        }

        if let Some((texture, view, extent)) = self.material_preview_renderer.ui_texture() {
            let existing_id = self
                .ui_material_preview
                .as_ref()
                .map(|registered| registered.id);
            let unchanged = self.ui_material_preview.as_ref().is_some_and(|registered| {
                Arc::ptr_eq(&registered.texture, &texture) && Arc::ptr_eq(&registered.view, &view)
            });

            if !unchanged {
                if let Some(id) = existing_id {
                    if backend.update_texture(&self.gpu_context.device, id, &texture, &view, extent)
                    {
                        if let Some(registered) = self.ui_material_preview.as_mut() {
                            registered.source_texture = texture.clone();
                            registered.source_view = view.clone();
                            registered.texture = texture.clone();
                            registered.view = view.clone();
                        }
                    } else {
                        backend.unregister_texture(id);
                        self.ui_material_preview = None;
                    }
                }

                if self.ui_material_preview.is_none()
                    && let Some(id) =
                        backend.register_texture(&self.gpu_context.device, &texture, &view, extent)
                {
                    self.ui_material_preview = Some(RegisteredUiTexture {
                        id,
                        source_texture: texture.clone(),
                        source_view: view.clone(),
                        texture,
                        view,
                    });
                }
            }
        } else if let Some(registered) = self.ui_material_preview.take() {
            backend.unregister_texture(registered.id);
        }
    }

    pub(crate) fn set_material_preview(&mut self, material: Option<crate::MaterialId>) {
        self.material_preview_renderer.set_material(material);
    }

    pub(crate) fn render(&mut self, render_input: RenderFrameInput<'_>, asset_store: &AssetStore) {
        self.render_frame(render_input, asset_store);
    }

    fn render_frame(&mut self, render_input: RenderFrameInput<'_>, asset_store: &AssetStore) {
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

            self.material_preview_renderer.render(
                &mut encoder,
                &self.gpu_context,
                &self.gpu_manager,
                &self.gpu_cache,
                &self.pipeline_manager,
            );

            if let Some(backend) = self.ui_backend.as_mut()
                && let Err(error) = UiWgpuBackend::render(
                    backend.as_mut(),
                    &mut encoder,
                    &target,
                    &self.gpu_context.device,
                    &self.gpu_context.queue,
                )
            {
                log::error!("UI backend rendering failed: {error}");
            }

            self.gpu_context.queue.submit([encoder.finish()]);
            frame.present();
        }
    }
}
