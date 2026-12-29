use legion::EntityStore;

use crate::app::domain::events::DomainEvent::Selection;
use crate::app::domain::events::SelectionEvent;
use crate::app::{
    App,
    domain::events::{AssetEvent, CameraEvent, DomainEvent, EntityEvent, GlobalEvent, SceneEvent},
};
use crate::ecs::components::{LightComponent, TagComponent, TransformComponent};
use crate::ecs::entity_id::EntityRawU64;
use crate::editor::{
    AlphaMode as AppAlphaMode, EditorCommand, EditorEvent, EntityCommand, MaterialCommand,
    MaterialDesc as AppMaterialDesc, MaterialTextureSlot as AppMaterialTextureSlot, PickCommand,
    TransformData,
};
use orbis_engine::assets::TextureId as EngineTextureId;
use orbis_engine::assets::material_desc::{
    AlphaMode as EngineAlphaMode, MaterialTextureSlot as EngineMaterialTextureSlot,
    TextureTransform as EngineTextureTransform,
};
use orbis_engine::engine::application::EngineRequestSink;

impl App {
    pub(crate) fn dispatch_editor_command(
        &mut self,
        command: EditorCommand,
        requests: &mut dyn EngineRequestSink,
    ) -> Option<EditorEvent> {
        match command {
            EditorCommand::Selection(command) => {
                self.selection_command(command);
                None
            }
            EditorCommand::Entity(command) => self.entity_command(command),
            EditorCommand::Scene(command) => {
                self.scene_command(command);
                None
            }
            EditorCommand::Asset(command) => {
                self.asset_command(command);
                None
            }
            EditorCommand::Material(command) => {
                self.material_command(command);
                Some(EditorEvent::InspectorChanged)
            }
            EditorCommand::Camera(command) => {
                self.camera_command(command);
                None
            }
            EditorCommand::Global(command) => {
                self.global_command(command);
                None
            }
            EditorCommand::Pick(PickCommand::Region { origin, size }) => {
                requests.readback_selection(origin, size);
                None
            }
            EditorCommand::Exit => None,
        }
    }

    fn entity_command(&mut self, command: EntityCommand) -> Option<EditorEvent> {
        match command {
            EntityCommand::SetTransform { entity, transform } => {
                if let Ok(mut entry) = self
                    .current_scene
                    .world
                    .entry_mut(EntityRawU64::from_raw_u64(entity))
                    && let Ok(component) = entry.get_component_mut::<TransformComponent>()
                {
                    *component = TransformComponent {
                        position: transform.translation,
                        rotation: transform.rotation,
                        scale: transform.scale,
                    };
                }
                Some(EditorEvent::TransformChanged { entity, transform })
            }
            EntityCommand::SetName { entity, name } => {
                if let Ok(mut entry) = self
                    .current_scene
                    .world
                    .entry_mut(EntityRawU64::from_raw_u64(entity))
                    && let Ok(tag) = entry.get_component_mut::<TagComponent>()
                {
                    tag.name = name.clone();
                }
                Some(EditorEvent::NameChanged { entity, name })
            }
            EntityCommand::SetLight { entity, light } => {
                let raw_entity = EntityRawU64::from_raw_u64(entity);
                if let Ok(mut entry) = self.current_scene.world.entry_mut(raw_entity)
                    && let Ok(component) = entry.get_component_mut::<LightComponent>()
                {
                    component.color = light.color;
                    component.directional = light.directional;
                    component.cast_shadow = light.cast_shadow;
                    component.frustum = light.frustum;
                }
                Some(EditorEvent::LightChanged { entity, light })
            }
            EntityCommand::Remove { entities } => {
                for entity in entities {
                    self.send_domain_event(DomainEvent::Entity(EntityEvent::RemoveEntity(
                        EntityRawU64::from_raw_u64(entity),
                    )));
                }
                None
            }
            EntityCommand::BeginTransformEdit { entity } => {
                let entity = EntityRawU64::from_raw_u64(entity);
                if let Some(transform) = self.transform_for(entity) {
                    self.transform_edit = Some((
                        entity,
                        TransformData {
                            translation: transform.position,
                            rotation: transform.rotation,
                            scale: transform.scale,
                        },
                    ));
                }
                None
            }
            EntityCommand::EndTransformEdit { entity } => {
                let entity = EntityRawU64::from_raw_u64(entity);
                self.transform_edit.take().filter(|(id, _)| *id == entity);
                None
            }
            EntityCommand::AddLight => {
                self.send_domain_event(DomainEvent::Entity(EntityEvent::AddLight));
                None
            }
            EntityCommand::AddParent { entity } => {
                self.send_domain_event(DomainEvent::Entity(EntityEvent::AddParent(
                    EntityRawU64::from_raw_u64(entity),
                )));
                None
            }
            EntityCommand::SetEnabled { entity, enabled } => {
                self.send_domain_event(DomainEvent::Entity(EntityEvent::DisableEntity(
                    EntityRawU64::from_raw_u64(entity),
                    !enabled,
                )));
                None
            }
        }
    }

    fn selection_command(&mut self, command: crate::editor::SelectionCommand) {
        use crate::editor::SelectionCommand;

        match command {
            SelectionCommand::Select { entities } => {
                self.send_domain_event(Selection(SelectionEvent::Select(entities)));
            }
            SelectionCommand::SelectIbl { id } => {
                self.send_domain_event(Selection(SelectionEvent::SelectIbl(id)));
            }
        }
    }

    fn scene_command(&mut self, command: crate::editor::SceneCommand) {
        use crate::editor::SceneCommand;

        match command {
            SceneCommand::Open(path) => {
                self.send_domain_event(DomainEvent::Scene(SceneEvent::Open(path)))
            }
            SceneCommand::Save => self.send_domain_event(DomainEvent::Scene(SceneEvent::Save)),
            SceneCommand::SaveAs(path) => {
                self.send_domain_event(DomainEvent::Scene(SceneEvent::SaveAs(path)))
            }
            SceneCommand::Clear => {
                self.send_domain_event(DomainEvent::Scene(SceneEvent::ClearScene))
            }
            SceneCommand::CreateDemoCube => self.send_domain_event(DomainEvent::Scene(
                SceneEvent::CreateDemoCube(TransformComponent::default()),
            )),
        }
    }

    fn asset_command(&mut self, command: crate::editor::AssetCommand) {
        use crate::editor::AssetCommand;

        match command {
            AssetCommand::ImportExternalFile(path) => {
                self.send_domain_event(DomainEvent::Assets(AssetEvent::ImportExternalFile(path)))
            }
            AssetCommand::AddIbl(path) => {
                self.send_domain_event(DomainEvent::Assets(AssetEvent::AddIbl(path)))
            }
        }
    }

    fn material_command(&mut self, command: MaterialCommand) {
        match command {
            MaterialCommand::Update { id, desc } => {
                self.send_domain_event(DomainEvent::Assets(AssetEvent::UpdateMaterial(id, desc)));
            }
        }
    }

    fn camera_command(&mut self, command: crate::editor::CameraCommand) {
        use crate::editor::CameraCommand;

        match command {
            CameraCommand::Recenter => {
                self.send_domain_event(DomainEvent::Camera(CameraEvent::RecenterCamera))
            }
            CameraCommand::SetFov(value) => {
                self.send_domain_event(DomainEvent::Camera(CameraEvent::CameraFov(value)))
            }
            CameraCommand::SetDistance(value) => {
                self.send_domain_event(DomainEvent::Camera(CameraEvent::CameraDistance(value)))
            }
            CameraCommand::SetNearFar { near, far } => self.send_domain_event(DomainEvent::Camera(
                CameraEvent::CameraNearFar((near.max(0.1), far.max(near + 0.1))),
            )),
        }
    }

    fn global_command(&mut self, command: crate::editor::GlobalCommand) {
        use crate::editor::GlobalCommand;

        match command {
            GlobalCommand::SetLightEnable(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::LightEnable(value)))
            }
            GlobalCommand::SetIblEnable(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::IblEnable(value)))
            }
            GlobalCommand::SetSkyboxEnable(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::SkyboxEnable(value)))
            }
            GlobalCommand::SetSkyboxBlur(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::SkyboxEnableBlur(value)))
            }
            GlobalCommand::SetAxisEnable(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::AxisEnable(value)))
            }
            GlobalCommand::SetBoundingBoxEnable(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::BboxEnable(value)))
            }
            GlobalCommand::SetBoundingBoxAxisAligned(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::BboxAxisAligned(value)))
            }
            GlobalCommand::SetMipsWithCompute(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::MipsCsEnable(value)))
            }
            GlobalCommand::SetEnvironmentRotation(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::EnvRotation(value)))
            }
            GlobalCommand::SetDebugCode(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::DebugCode(value)))
            }
            GlobalCommand::SetExposure(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::Exposure(value)))
            }
            GlobalCommand::SetIblIntensity(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::IblIntensity(value)))
            }
            GlobalCommand::SetTonemap(value) => {
                self.send_domain_event(DomainEvent::Global(GlobalEvent::TonemapFilter(value)))
            }
        }
    }
}

pub(crate) fn material_desc_to_engine(
    desc: AppMaterialDesc,
) -> orbis_engine::assets::material_desc::MaterialDesc {
    use AppMaterialTextureSlot as A;
    use EngineMaterialTextureSlot as E;

    let mut engine = orbis_engine::assets::material_desc::MaterialDesc {
        name: desc.name.clone(),
        alpha_mode: match desc.alpha_mode {
            AppAlphaMode::Opaque => EngineAlphaMode::Opaque,
            AppAlphaMode::Mask { alpha_cutoff } => EngineAlphaMode::Mask { alpha_cutoff },
            AppAlphaMode::Blend => EngineAlphaMode::Blend,
        },
        base_color_factor: desc.base_color_factor.into(),
        emissive_factor: desc.emissive_factor.into(),
        roughness_factor: desc.roughness_factor,
        metallic_factor: desc.metallic_factor,
        normal_scale: desc.normal_scale,
        occlusion_strength: desc.occlusion_strength,
        transmission: desc.transmission.map(|value| {
            orbis_engine::assets::material_desc::Transmission {
                factor: value.factor,
            }
        }),
        volume: desc
            .volume
            .map(|value| orbis_engine::assets::material_desc::Volume {
                thickness_factor: value.thickness_factor,
                attenuation_distance: value.attenuation_distance,
                attenuation_color: value.attenuation_color,
            }),
        ior: desc.ior,
        sheen: desc
            .sheen
            .map(|value| orbis_engine::assets::material_desc::Sheen {
                color_factor: value.color_factor,
                roughness_factor: value.roughness_factor,
            }),
        ..Default::default()
    };

    for (app_slot, engine_slot) in [
        (A::BaseColor, E::BaseColor),
        (A::Normal, E::Normal),
        (A::MetallicRoughness, E::MetallicRoughness),
        (A::Emissive, E::Emissive),
        (A::Occlusion, E::Occlusion),
        (A::Transmission, E::Transmission),
        (A::Volume, E::Volume),
    ] {
        if let Some(texture) = desc.texture(app_slot) {
            let transform = desc
                .uvtransform(app_slot)
                .map(|value| EngineTextureTransform {
                    offset: value.offset,
                    rotation: value.rotation,
                    scale: value.scale,
                });
            engine.set_texture(
                Some(EngineTextureId::from_raw(texture.raw())),
                engine_slot,
                desc.texture_coord(app_slot),
                transform,
            );
        } else {
            engine.set_texture_metadata(
                engine_slot,
                desc.texture_coord(app_slot),
                desc.uvtransform(app_slot)
                    .map(|value| EngineTextureTransform {
                        offset: value.offset,
                        rotation: value.rotation,
                        scale: value.scale,
                    }),
            );
            engine.clear_texture(engine_slot);
        }
        engine.slot_set(engine_slot, desc.slot_get(app_slot));
    }
    engine
}
