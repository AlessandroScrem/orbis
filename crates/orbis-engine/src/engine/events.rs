use std::path::PathBuf;

use crate::assets::IblId;

/// Platform lifecycle information forwarded to the application coordinator.
#[derive(Debug)]
pub enum PlatformEvent {
    Resized { width: u32, height: u32 },
    CloseRequested,
}


/// Events sent by the platform bridge or application to the engine runtime.
#[derive(Debug)]
pub enum RuntimeEvent {
    CloseRequested,
    DroppedFile(PathBuf),
    SetWindowTitle(String),
    UpdateIblMaps(IblId),
    ClearIblMaps,
    ReadbackSelection((u32, u32), (u32, u32)),
}
