use super::Runtime;
use crate::engine::Application;
use crate::engine::{PlatformEvent, EngineRequest, RuntimeRequest};
use crate::prelude::*;
use crate::input::InputEvent;
use crate::ui::{UiFrontend, UiFrontendFactory};
use winit::event::Event;

#[derive(Default)]
struct EngineRequestBatch {
    runtime_requests: Vec<RuntimeRequest>,
    window_title: Option<String>,
    close_requested: bool,
}

fn collect_engine_requests(requests: impl IntoIterator<Item = EngineRequest>) -> EngineRequestBatch {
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
        self.request_engine(EngineRequest::Runtime(RuntimeRequest::ReadbackSelection(origin, size)));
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
    ui_factory: Box<dyn UiFrontendFactory>,
    ui_frontend: Option<Box<dyn UiFrontend>>,
}

impl<A: Application> Engine<A> {
    pub(crate) fn new(app: A, ui_factory: Box<dyn UiFrontendFactory>) -> Self {
        Self {
            app,
            runtime: None,
            requests: EngineRequestQueue::new(),
            runtime_requests: Vec::new(),
            ui_factory,
            ui_frontend: None,
        }
    }

    pub(crate) fn resume(&mut self, window: std::sync::Arc<winit::window::Window>) {
        if self.runtime.is_some() {
            return;
        }

        debug!("App resumed");
        let Self { app, ui_factory, runtime: runtime_slot, ui_frontend: frontend_slot, .. } = self;
        app.init();
        let size = window.inner_size();
        let (runtime, imgui_context) = Runtime::new(
            window.clone(),
            (size.width, size.height),
            window.scale_factor(),
        );
        let frontend = ui_factory.create(
            &window,
            imgui_context,
            runtime.gpu_context.get_adapter_string(),
        );
        *runtime_slot = Some(runtime);
        *frontend_slot = Some(frontend);
    }

    /// Dispatches platform lifecycle messages without routing them through the app command bus.
    pub(crate) fn handle_platform_message(&mut self, event: PlatformEvent) {
        let Some(runtime) = self.runtime.as_mut() else { return; };
        match &event {
            PlatformEvent::Resized { width, height } => {
                if *width == 0 || *height == 0 { return; }
                runtime.resize(*width, *height);
            }
            PlatformEvent::CloseRequested => runtime.wait_for_exit = true,
            PlatformEvent::DroppedFile(_) => {}
        }
        self.app.on_platform_event(event);
    }

    /// Sends native events to the UI frontend before updating engine input.
    pub(crate) fn handle_ui_platform_event(
        &mut self,
        window: &winit::window::Window,
        event: &Event<()>,
    ) -> bool {
        if self.runtime.is_none() {
            return false;
        }
        let Some(frontend) = self.ui_frontend.as_mut() else { return false; };
        frontend.handle_event(window, event);
        frontend.want_capture_mouse()
    }

    pub(crate) fn handle_input_event(&mut self, event: InputEvent, capture_mouse: bool) {
        if let Some(runtime) = self.runtime.as_mut() {
            runtime.handle_input_event(event, capture_mouse);
        }
    }

    /// Runs one frame in this order:
    /// 1. Collect input and process runtime events.
    /// 2. If minimized, stop before application/GPU work.
    /// 3. Update application state, synchronize GPU assets, update UI, and render.
    ///
    /// Window-system APIs are handled by `orbis-platform`; this method only coordinates
    /// the engine and runtime layers.
    pub(crate) fn tick(&mut self, minimized: bool, window: &winit::window::Window) -> Option<String> {
        let Self { app, requests, runtime_requests, runtime, ui_frontend, .. } = self;
        let Some(runtime) = runtime else {
            return None;
        };

        let window_title = Self::process_frame_events(app, requests, runtime_requests, runtime);
        if minimized {
            return window_title;
        }

        let frontend = ui_frontend.as_mut().expect("UI frontend must be initialized with the runtime");
        Self::update_and_render_frame(app, requests, runtime_requests, runtime, window, frontend.as_mut());
        window_title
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
            app.on_platform_event(PlatformEvent::CloseRequested);
        }
        runtime_requests.extend(batch.runtime_requests);
        runtime.handle_runtime_requests(runtime_requests.drain(..));
        batch.window_title
    }

    fn update_and_render_frame(
        app: &mut A,
        requests: &mut EngineRequestQueue,
        runtime_requests: &mut Vec<RuntimeRequest>,
        runtime: &mut Runtime,
        window: &winit::window::Window,
        frontend: &mut dyn UiFrontend,
    ) {
        app.on_update(requests);
        runtime.sync_gpu_assets(app.asset_store_mut(), runtime_requests);
        let (statistics, resources) = runtime.update_ui(app.asset_store());
        frontend.update_statistics(statistics, resources);
        app.on_events(requests);
        let textures = runtime.ui_textures();
        let material_preview = frontend.build(window, &textures);
        runtime.set_material_preview(material_preview);
        let render_input = app.render_data();
        runtime.render(render_input, app.asset_store(), frontend.draw_data());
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
        assert!(matches!(&batch.runtime_requests[0], RuntimeRequest::ClearIblMaps));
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
