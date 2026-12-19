//! Dear ImGui backend for ORBIS UI.
//!
//! This crate is introduced as the boundary for the current imgui-rs
//! integration. The existing runtime, editor panels, input flow, texture
//! registry, and renderer are intentionally not migrated in this first
//! scaffolding commit.
//!
//! Subsequent steps will move the concrete imgui Context, WinitPlatform,
//! texture registration, and wgpu rendering implementation into this crate,
//! while exposing only the contracts from `orbis-ui` to the rest of ORBIS.
