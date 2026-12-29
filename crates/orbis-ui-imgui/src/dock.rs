const LEFT_PANEL_RATIO: f32 = 0.22;
const RIGHT_PANEL_RATIO: f32 = LEFT_PANEL_RATIO / (1.0 - LEFT_PANEL_RATIO);
const PROPERTIES_PANEL_RATIO: f32 = 0.45;

pub(super) struct DockState {
    initialized: bool,
}

impl DockState {
    pub(super) fn new() -> Self {
        Self { initialized: false }
    }

    pub(super) fn begin_frame<'a>(&mut self, context: &'a mut imgui::Context) -> &'a mut imgui::Ui {
        let display_size = context.io().display_size;

        if !self.initialized {
            context.style_mut().window_min_size[0] = display_size[0] * LEFT_PANEL_RATIO;
        }

        let ui = context.frame();

        let dockspace_id = unsafe {
            imgui::sys::igDockSpaceOverViewport(
                imgui::sys::igGetMainViewport(),
                imgui::sys::ImGuiDockNodeFlags_PassthruCentralNode as i32,
                std::ptr::null(),
            )
        };

        if !self.initialized {
            initialize_default_dock_layout(dockspace_id, display_size);
            self.initialized = true;
        }

        ui
    }
}

fn initialize_default_dock_layout(dockspace_id: u32, display_size: [f32; 2]) {
    let size = imgui::sys::ImVec2 {
        x: display_size[0].max(1.0),
        y: display_size[1].max(1.0),
    };

    // DockBuilder is an internal Dear ImGui API.
    // Keep its unsafe FFI calls isolated in this function.
    unsafe {
        imgui::sys::igDockBuilderRemoveNode(dockspace_id);
        imgui::sys::igDockBuilderAddNode(dockspace_id, imgui::sys::ImGuiDockNodeFlags_DockSpace);
        imgui::sys::igDockBuilderSetNodeSize(dockspace_id, size);

        let mut left = 0;
        let mut remaining = 0;

        imgui::sys::igDockBuilderSplitNode(
            dockspace_id,
            imgui::sys::ImGuiDir_Left,
            LEFT_PANEL_RATIO,
            &mut left,
            &mut remaining,
        );

        let mut right = 0;
        let mut center = 0;

        imgui::sys::igDockBuilderSplitNode(
            remaining,
            imgui::sys::ImGuiDir_Right,
            RIGHT_PANEL_RATIO,
            &mut right,
            &mut center,
        );

        let mut properties = 0;
        let mut entities = 0;

        imgui::sys::igDockBuilderSplitNode(
            left,
            imgui::sys::ImGuiDir_Down,
            PROPERTIES_PANEL_RATIO,
            &mut properties,
            &mut entities,
        );

        imgui::sys::igDockBuilderDockWindow(c"Entities".as_ptr(), entities);
        imgui::sys::igDockBuilderDockWindow(c"Properties".as_ptr(), properties);
        imgui::sys::igDockBuilderDockWindow(c"Settings".as_ptr(), right);

        imgui::sys::igDockBuilderFinish(dockspace_id);
    }
}
