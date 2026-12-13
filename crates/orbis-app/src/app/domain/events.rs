use orbis_engine::assets::LoadedScene;
use orbis_engine::assets::material_desc::MaterialDesc;
use orbis_engine::assets::{IblId, MaterialId};
use orbis_engine::ecs::components::*;
use std::path::PathBuf;

use legion::Entity;

#[allow(clippy::large_enum_variant)]
pub enum DomainEvent {
    Scene(SceneEvent),
    Camera(CameraEvent),
    Global(GlobalEvent),
    Assets(AssetEvent),
    Entity(EntityEvent),
    Selection(SelectionEvent),
}

pub enum SceneEvent {
    Save,
    SaveAs(PathBuf),
    Open(PathBuf),
    AddComponent(LoadedScene, TransformComponent),
    CreateDemoCube(TransformComponent),
    AddLightComponent(LightComponent, TagComponent, TransformComponent),
    ClearScene,
}

pub enum SelectionEvent {
    Hovered(Option<Entity>),
    Select(Vec<u64>),
    SelectIbl(IblId),
}

#[allow(clippy::large_enum_variant)]
pub enum AssetEvent {
    LoadGltf(PathBuf),
    AddIbl(PathBuf),
    UpdateMaterial(MaterialId, MaterialDesc),
}

pub enum EntityEvent {
    AddLight,
    RemoveEntity(Entity),
    AddParent(Entity),
    EnableAllLight(bool),
    DisableEntity(Entity, bool),
}
pub enum GlobalEvent {
    LightEnable(bool),
    IblEnable(bool),
    SkyboxEnable(bool),
    SkyboxEnableBlur(bool),
    AxisEnable(bool),
    BboxEnable(bool),
    BboxAxisAligned(bool),
    DebugCode(u32),
    Exposure(f32),
    IblIntensity(f32),
    TonemapFilter(u32),
    MipsCsEnable(bool),
    EnvRotation(f32),
}

pub enum CameraEvent {
    CameraOrbit(f64, f64),
    CameraPan(f64, f64),
    CameraZoom(f32),
    RecenterCamera,
    CameraFov(f32),
    CameraDistance(f32),
    CameraNearFar((f32, f32)),
}
