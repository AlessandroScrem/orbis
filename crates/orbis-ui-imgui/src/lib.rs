//! Dear ImGui backend for ORBIS UI.
//!
//! This crate is the only layer that should depend on Dear ImGui, its Winit
//! integration, and its wgpu renderer. The host owns the render loop and
//! supplies the command encoder and target for each UI pass.

mod backend;
mod ui;

pub use backend::{ImguiBackend, ImguiRenderer};
