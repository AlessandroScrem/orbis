use crate::{Ui, UiEvent, UiInput, UiInteraction, UiTree};

/// Per-frame information supplied by the host before building UI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiFrameInfo {
    pub delta_seconds: f32,
    pub logical_size: [f32; 2],
    pub scale_factor: f32,
}

/// Toolkit backend lifecycle used by the Engine.
///
/// Rendering remains backend-specific: a concrete backend crate owns its
/// renderer and exposes the integration needed by the Engine without
/// introducing renderer types into this crate.
pub trait UiBackend {
    /// Delivers a platform event after it has been translated to UI types.
    fn handle_event(&mut self, event: UiEvent);

    /// Starts a UI frame using host-provided timing and surface dimensions.
    fn begin_frame(&mut self, frame: UiFrameInfo);

    /// Builds the application UI for the current frame.
    fn build(&mut self, content: &mut dyn FnMut(&mut dyn Ui));

    /// Builds legacy widgets and a semantic IR tree in one native UI frame.
    ///
    /// Backends that do not support mixed rendering may keep the legacy UI;
    /// the default implementation intentionally returns no IR interactions.
    fn build_with_ir(
        &mut self,
        content: &mut dyn FnMut(&mut dyn Ui) -> UiTree,
    ) -> Vec<UiInteraction> {
        self.build(&mut |ui| { let _ = content(ui); });
        Vec::new()
    }

    /// Returns the input/capture state produced by the backend.
    fn input(&self) -> UiInput;
}
