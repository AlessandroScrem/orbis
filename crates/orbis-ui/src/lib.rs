//! Renderer- and toolkit-independent UI contracts for ORBIS.
//!
//! This crate intentionally does not depend on wgpu, winit, or a concrete UI
//! library. Concrete integrations belong in backend crates such as
//! `orbis-ui-imgui`.

mod texture;

pub use texture::UiTextureId;

/// Immediate-mode UI operations used by ORBIS application code.
///
/// The interface is deliberately small at this stage. It will grow only as
/// existing ORBIS panels are migrated away from their concrete UI toolkit.
pub trait Ui {
    /// Begins a window.
    ///
    /// Returns `true` when the window contents should be emitted. Call
    /// [`Ui::end_window`] only when this returns `true`.
    fn begin_window(&mut self, name: &str) -> bool;

    /// Ends the current window.
    fn end_window(&mut self);

    /// Emits plain text.
    fn text(&mut self, text: &str);

    /// Emits a button and returns whether it was activated.
    fn button(&mut self, label: &str) -> bool;

    /// Emits a checkbox. Returns whether its value changed.
    fn checkbox(&mut self, label: &str, value: &mut bool) -> bool;

    /// Displays an engine-owned texture.
    fn image(&mut self, texture: UiTextureId, size: [f32; 2]);

    /// Emits a visual separator.
    fn separator(&mut self);
}
