use std::path::PathBuf;

use crate::assets::IblId;

/// Platform lifecycle information forwarded to the application coordinator.
#[derive(Debug)]
pub enum PlatformEvent {
    Resized { width: u32, height: u32 },
    CloseRequested,
    DroppedFile(PathBuf),
}

/// Requests issued by the application to the engine coordinator.
#[derive(Debug)]
pub(crate) enum EngineRequest {
    CloseRequested,
    SetWindowTitle(String),
    UpdateIblMaps(IblId),
    ClearIblMaps,
    ReadbackSelection((u32, u32), (u32, u32)),
}

/// GPU/runtime work after platform lifecycle requests have been handled.
#[derive(Debug)]
pub(crate) enum RuntimeRequest {
    UpdateIblMaps(IblId),
    ClearIblMaps,
    ReadbackSelection((u32, u32), (u32, u32)),
}
