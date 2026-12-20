use super::Runtime;
use crate::engine::Application;
use crate::engine::{EngineRequest, PlatformEvent, RuntimeRequest};
use crate::input::InputEvent;
use crate::prelude::*;
use orbis_ui_wgpu::UiWgpuBackendFactory;
use orbis_ui::{Ui, UiEvent, UiFrameInfo, UiInput, UiTextureId};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use std::sync::Arc;

#[derive(Default)]
struct EngineRequestBatch {
    runtime_requests: Vec<RuntimeRequest>,
    window_title: Option<String>,
    close_requested: bool,
}

fn collect_engine_requests(
    requests: impl IntoIterator<Item = EngineRequest>,
) -> EngineRequestBatch {
    let mut batch = EngineRequestBatch::default();
    for request in requests {
        match request {
            EngineRequest::CloseRequested => batch.close_requested = true,
            EngineRequest::SetWindowTitle(title) => batch.window_title = Some(title),
            EngineRequest::Runtime(request) => batch.runtime_requests.push(request),
        }
    }
    batch
}

pub(crate) struct EngineRequestQueue {
    engine_requests: std::collections::VecDeque<EngineRequest>,
}

impl Default for EngineRequestQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl super::application::EngineRequestSink for EngineRequestQueue {
    fn request_close(&mut self) {
        self.request_engine(EngineRequest::CloseRequested);
    }

    fn set_window_title(&mut self, title: String) {
        self.request_engine(EngineRequest::SetWindowTitle(title));
    }

    fn update_ibl_maps(&mut self, id: crate::assets::IblId) {
        self.request_engine(EngineRequest::Runtime(RuntimeRequest::UpdateIblMaps(id)));
    }

    fn clear_ibl_maps(&mut self) {
        self.request_engine(EngineRequest::Runtime(RuntimeRequest::ClearIblMaps));
    }

    fn readback_selection(&mut self, origin: (u32, u32), size: (u32, u32)) {
        self.request_engine(EngineRequest::Runtime(RuntimeRequest::ReadbackSelection(
            origin, size,
        )));
    }
}

impl EngineRequestQueue {
    pub(crate) fn new() -> Self {
        Self {
            engine_requests: std::collections::VecDeque::new(),
        }
    }

    pub(crate) fn request_engine(&mut self, request: EngineRequest) {
        self.engine_requests.push_back(request);
    }

    pub(crate) fn drain_engine_requests(&mut self) -> Vec<EngineRequest> {
        self.engine_requests.drain(..).collect()
    }
}

pub(crate) struct Engine<A: Application> {
    pub app: A,
    pub runtime: Option<Runtime>,
    requests: EngineRequestQueue,
    runtime_requests: Vec<RuntimeRequest>,
    ui_backend_factory: Option<Box<dyn UiWgpuBackendFactory>>,
}

impl<A: Application> Engine<A> {
    pub(crate) fn new(app: A) -> Self {
        Self {
            app,
            runtime: None,
            requests: EngineRequestQueue::new(),
            runtime_requests: Vec::new(),
            ui_backend_factory: None,
        }
    }

    pub(crate) fn new_with_ui_backend_factory(
        app: A,
        factory: Box<dyn UiWgpuBackendFactory>,
    ) -> Self {
        let mut engine = Self::new(app);
        engine.ui_backend_factory = Some(factory);
        engine
    }

    pub(crate) fn ui_input(&self) -> Option<UiInput> {
        self.runtime.as_ref().and_then(Runtime::ui_input)
    }

    pub(crate) fn has_ui_backend(&self) -> bool {
        self.ui_backend_factory.is_some()
    }

    pub(crate) fn handle_ui_event(&mut self, event: UiEvent) {
        if let Some(runtime) = self.runtime.as_mut() {
            runtime.handle_ui_event(event);
        }
    }

    pub(crate) fn register_ui_texture(
        &mut self,
        texture: &std::sync::Arc<wgpu::Texture>,
        view: &std::sync::Arc<wgpu::TextureView>,
        extent: wgpu::Extent3d,
    ) -> Option<UiTextureId> {
        self.runtime.as_mut()?.register_ui_texture(texture, view, extent)
    }

    pub(crate) fn update_ui_texture(
        &mut self,
        id: UiTextureId,
        texture: &std::sync::Arc<wgpu::Texture>,
        view: &std::sync::Arc<wgpu::TextureView>,
        extent: wgpu::Extent3d,
    ) -> bool {
        self.runtime.as_mut().is_some_and(|runtime| {
            runtime.update_ui_texture(id, texture, view, extent)
        })
    }

    pub(crate) fn unregister_ui_texture(&mut self, id: UiTextureId) -> bool {
        self.runtime.as_mut().is_some_and(|runtime| runtime.unregister_ui_texture(id))
    }

    pub(crate) fn resume<W>(
        &mut self,
        window: Arc<W>,
        window_size: (u32, u32),
    ) -> Option<String>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        if self.runtime.is_some() {
            return None;
        }

        debug!("App resumed");
        self.app.init();
        let runtime = Runtime::new(
            window,
            window_size,
            self.ui_backend_factory.as_deref(),
        );
        let adapter_string = runtime.gpu_context.get_adapter_string();
        self.runtime = Some(runtime);
        Some(adapter_string)
    }

    /// Dispatches platform lifecycle messages without routing them through the app command bus.
    pub(crate) fn handle_platform_message(&mut self, event: PlatformEvent) {
        let Some(runtime) = self.runtime.as_mut() else {
            return;
        };
        match event {
            PlatformEvent::Resized { width, height } => {
                if width == 0 || height == 0 {
                    return;
                }
                runtime.resize(width, height);
                self.app.on_viewport_resized(width, height);
            }
            PlatformEvent::CloseRequested => {
                runtime.wait_for_exit = true;
                self.app.on_shutdown();
            }
            PlatformEvent::DroppedFile(path) => self.app.on_file_dropped(path),
        }
    }

    pub(crate) fn handle_input_event(&mut self, event: InputEvent, capture_mouse: bool) {
        if let Some(runtime) = self.runtime.as_mut() {
            runtime.handle_input_event(event, capture_mouse);
        }
    }

    pub(crate) fn tick_ui<F>(
        &mut self,
        minimized: bool,
        frame: UiFrameInfo,
        mut build: F,
    ) -> Option<String>
    where
        F: FnMut(
            &mut dyn Ui,
            &super::statistics::EngineUiSnapshot,
        ) -> Option<u32>,
    {
        let Self {
            app,
            requests,
            runtime_requests,
            runtime,
            ..
        } = self;
        let Some(runtime) = runtime else {
            return None;
        };

        let window_title = Self::process_frame_events(app, requests, runtime_requests, runtime);
        if minimized {
            return window_title;
        }

        app.on_update(requests);
        runtime.sync_gpu_assets(app.asset_store_mut(), runtime_requests);
        let ui_snapshot = runtime.update_ui(app.asset_store());
        app.on_events(requests);
        let mut material_preview = None;
        runtime.build_ui(frame, &mut |ui| {
            material_preview = build(ui, &ui_snapshot);
        });
        runtime.set_material_preview(material_preview.map(crate::MaterialId::from_raw));
        let render_input = app.render_data();
        runtime.render(render_input, app.asset_store());
        window_title
    }

    pub(crate) fn tick_ui_mixed<F>(
        &mut self,
        minimized: bool,
        frame: UiFrameInfo,
        mut build: F,
    ) -> (Option<String>, Vec<orbis_ui::UiInteraction>)
    where
        F: FnMut(&mut dyn Ui, &super::statistics::EngineUiSnapshot) -> (Option<u32>, orbis_ui::UiTree),
    {
        let Self { app, requests, runtime_requests, runtime, .. } = self;
        let Some(runtime) = runtime else {
            return (None, Vec::new());
        };

        let window_title = Self::process_frame_events(app, requests, runtime_requests, runtime);
        if minimized {
            return (window_title, Vec::new());
        }

        app.on_update(requests);
        runtime.sync_gpu_assets(app.asset_store_mut(), runtime_requests);
        let ui_snapshot = runtime.update_ui(app.asset_store());
        app.on_events(requests);
        let mut material_preview = None;
        let interactions = runtime.build_ui_mixed(frame, &mut |ui| {
            let (preview, tree) = build(ui, &ui_snapshot);
            material_preview = preview;
            tree
        });
        runtime.set_material_preview(material_preview.map(crate::MaterialId::from_raw));
        let render_input = app.render_data();
        runtime.render(render_input, app.asset_store());
        (window_title, interactions)
    }

    pub(crate) fn tick_ui_ir(
        &mut self,
        minimized: bool,
        frame: UiFrameInfo,
        tree: &orbis_ui::UiTree,
    ) -> (Option<String>, Vec<orbis_ui::UiInteraction>) {
        let Self {
            app,
            requests,
            runtime_requests,
            runtime,
            ..
        } = self;
        let Some(runtime) = runtime else {
            return (None, Vec::new());
        };

        let window_title = Self::process_frame_events(app, requests, runtime_requests, runtime);
        if minimized {
            return (window_title, Vec::new());
        }

        app.on_update(requests);
        runtime.sync_gpu_assets(app.asset_store_mut(), runtime_requests);
        runtime.update_ui(app.asset_store());
        app.on_events(requests);
        let interactions = runtime.build_ui_ir(frame, tree);
        runtime.set_material_preview(None);
        let render_input = app.render_data();
        runtime.render(render_input, app.asset_store());
        (window_title, interactions)
    }

    fn process_frame_events(
        app: &mut A,
        requests: &mut EngineRequestQueue,
        runtime_requests: &mut Vec<RuntimeRequest>,
        runtime: &mut Runtime,
    ) -> Option<String> {
        app.on_input(runtime.handle_input());

        let batch = collect_engine_requests(requests.drain_engine_requests());
        if batch.close_requested {
            runtime.wait_for_exit = true;
            app.on_shutdown();
        }
        runtime_requests.extend(batch.runtime_requests);
        runtime.handle_runtime_requests(runtime_requests.drain(..));
        batch.window_title
    }


}

#[cfg(test)]
mod tests {
    use super::EngineRequestQueue;
    use crate::engine::EngineRequest;

    #[test]
    fn engine_requests_are_split_by_owner() {
        use super::collect_engine_requests;
        use crate::engine::{EngineRequest, RuntimeRequest};

        let batch = collect_engine_requests([
            EngineRequest::SetWindowTitle("first".into()),
            EngineRequest::Runtime(RuntimeRequest::ClearIblMaps),
            EngineRequest::CloseRequested,
            EngineRequest::SetWindowTitle("last".into()),
            EngineRequest::Runtime(RuntimeRequest::ReadbackSelection((1, 2), (3, 4))),
        ]);

        assert!(batch.close_requested);
        assert_eq!(batch.window_title.as_deref(), Some("last"));
        assert_eq!(batch.runtime_requests.len(), 2);
        assert!(matches!(
            &batch.runtime_requests[0],
            RuntimeRequest::ClearIblMaps
        ));
        assert!(matches!(
            &batch.runtime_requests[1],
            RuntimeRequest::ReadbackSelection((1, 2), (3, 4))
        ));
    }

    #[test]
    fn request_queue_preserves_order_and_drains_once() {
        let mut requests = EngineRequestQueue::new();
        requests.request_engine(EngineRequest::SetWindowTitle("first".into()));
        requests.request_engine(EngineRequest::SetWindowTitle("second".into()));

        let drained = requests.drain_engine_requests();
        assert!(matches!(&drained[..], [
            EngineRequest::SetWindowTitle(first),
            EngineRequest::SetWindowTitle(second)
        ] if first == "first" && second == "second"));
        assert!(requests.drain_engine_requests().is_empty());
    }
}
