use std::path::PathBuf;

use crate::assets::IblId;

/// Platform lifecycle information forwarded to the application coordinator.
#[derive(Debug)]
pub enum PlatformEvent {
    Resized { width: u32, height: u32 },
    CloseRequested,
    DroppedFile(PathBuf),
}

/// Events sent by the platform bridge or application to the engine runtime.
#[derive(Debug)]
pub(crate) enum EngineRequest {
    CloseRequested,
    SetWindowTitle(String),
    UpdateIblMaps(IblId),
    ClearIblMaps,
    ReadbackSelection((u32, u32), (u32, u32)),
}
