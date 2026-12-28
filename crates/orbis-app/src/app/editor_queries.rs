use legion::{Entity, EntityStore, IntoQuery};

use crate::app::App;
use crate::ecs::components::{
    BoundingBoxComponent, HierarchyComponent, LightComponent, MeshComponent, TagComponent,
    TransformComponent,
};
use crate::ecs::entity_id::EntityRawU64;
use crate::editor::{
    AlphaMode as AppAlphaMode, BoundingBoxData, EditorSettingsData, EntityData, EntityId,
    HierarchyData, HierarchyNode, IblData, IblId, InspectorData, InspectorSection, LightData,
    MaterialDesc, MaterialDto, MaterialId, MaterialTextureSlot as AppMaterialTextureSlot, MeshData,
    SceneSettingsData, Sheen as AppSheen, TextureData, TextureId,
    TextureTransform as AppTextureTransform, TransformData, Transmission as AppTransmission,
    Volume as AppVolume,
};

impl App {
    pub(crate) fn transform_for(&self, entity: Entity) -> Option<TransformComponent> {
        self.current_scene
            .world
            .entry_ref(entity)
            .ok()
            .and_then(|e| e.get_component::<TransformComponent>().ok().cloned())
    }

    pub(crate) fn entity_data(&self, id: EntityId) -> Option<EntityData> {
        let entry = self
            .current_scene
            .world
            .entry_ref(EntityRawU64::from_raw_u64(id))
            .ok()?;
        let name = entry
            .get_component::<TagComponent>()
            .map(|tag| tag.name.clone())
            .unwrap_or_else(|_| "<unnamed>".into());
        Some(EntityData { id, name })
    }

    pub(crate) fn hierarchy_data(&self) -> HierarchyData {
        let mut nodes = Vec::new();
        let mut query = <(Entity, &HierarchyComponent)>::query();
        for (entity, hierarchy) in query.iter(&self.current_scene.world) {
            let entry = self.current_scene.world.entry_ref(*entity).ok();
            let name = self
                .entity_data(entity.as_raw_u64())
                .map(|d| d.name)
                .unwrap_or_else(|| "<unnamed>".into());
            let visible =
                !crate::ecs::components::hierarchy::is_hidden(&self.current_scene.world, *entity);
            let is_light = entry
                .as_ref()
                .map(|e| e.get_component::<LightComponent>().is_ok())
                .unwrap_or(false);
            nodes.push(HierarchyNode {
                entity: entity.as_raw_u64(),
                parent: hierarchy.parent.map(|p| p.as_raw_u64()),
                name,
                visible,
                is_light,
            });
        }

        nodes.sort_by(|a, b| a.name.cmp(&b.name));
        HierarchyData { nodes }
    }

    pub(crate) fn children_data(&self, parent: EntityId) -> Vec<EntityData> {
        let Some(entry) = self
            .current_scene
            .world
            .entry_ref(EntityRawU64::from_raw_u64(parent))
            .ok()
        else {
            return Vec::new();
        };
        let Ok(hierarchy) = entry.get_component::<HierarchyComponent>() else {
            return Vec::new();
        };
        hierarchy
            .children
            .iter()
            .filter_map(|e| self.entity_data(e.as_raw_u64()))
            .collect()
    }

    pub(crate) fn inspector_data(&self, id: EntityId) -> Option<InspectorData> {
        let entry = self
            .current_scene
            .world
            .entry_ref(EntityRawU64::from_raw_u64(id))
            .ok()?;
        let name = entry
            .get_component::<TagComponent>()
            .map(|tag| tag.name.clone())
            .unwrap_or_else(|_| "<unnamed>".into());
        let transform = entry
            .get_component::<TransformComponent>()
            .map(|t| TransformData {
                translation: t.position,
                rotation: t.rotation,
                scale: t.scale,
            })
            .unwrap_or(TransformData {
                translation: [0.0; 3],
                rotation: [0.0; 3],
                scale: [1.0; 3],
            });
        let mesh = entry
            .get_component::<MeshComponent>()
            .ok()
            .map(|mesh| MeshData {
                id: format!("{:?}", mesh.handle),
            });

        let materials = entry
            .get_component::<MeshComponent>()
            .ok()
            .and_then(|mesh| self.asset_store.meshes.get(mesh.handle))
            .map(|mesh| {
                let mut ids = std::collections::HashSet::new();
                mesh.desc
                    .submeshes
                    .iter()
                    .filter_map(|submesh| {
                        if ids.insert(submesh.material) {
                            self.asset_store
                                .materials
                                .get(submesh.material)
                                .map(|material| MaterialDto {
                                    id: MaterialId::from_raw(submesh.material.raw()),
                                    name: material.desc.name.clone(),
                                    desc: material_desc_from_engine(&material.desc),
                                })
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|materials: &Vec<_>| !materials.is_empty());
        let bounding_box = entry
            .get_component::<BoundingBoxComponent>()
            .ok()
            .map(|bbox| BoundingBoxData {
                min: bbox.bounding_box.min,
                max: bbox.bounding_box.max,
                global_min: bbox.global_bounding_box.min,
                global_max: bbox.global_bounding_box.max,
            });

        let light = entry
            .get_component::<LightComponent>()
            .ok()
            .map(|light| LightData {
                color: light.color,
                directional: light.directional,
                cast_shadow: light.cast_shadow,
                frustum: light.frustum,
            });
        let mut sections = vec![InspectorSection::Transform(transform)];

        if let Some(mesh) = mesh {
            sections.push(InspectorSection::Mesh(mesh));
        }

        if let Some(materials) = materials {
            sections.push(InspectorSection::Materials(materials));
        }

        if let Some(bounding_box) = bounding_box {
            sections.push(InspectorSection::BoundingBox(bounding_box));
        }

        if let Some(light) = light {
            sections.push(InspectorSection::Light(light));
        }

        let visible = !crate::ecs::components::hierarchy::is_hidden(
            &self.current_scene.world,
            EntityRawU64::from_raw_u64(id),
        );

        Some(InspectorData {
            entity: id,
            name,
            visible,
            sections,
        })
    }

    pub(crate) fn texture_data(&self) -> Vec<TextureData> {
        self.asset_store
            .textures
            .iter()
            .map(|(id, asset)| {
                let (name, engine_usage) = match &asset.desc {
                    orbis_engine::assets::texture_asset::TextureDesc::File {
                        path, usage, ..
                    } => (
                        path.file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("Texture")
                            .to_owned(),
                        *usage,
                    ),
                    orbis_engine::assets::texture_asset::TextureDesc::Data {
                        size, usage, ..
                    } => (format!("Image {}x{}", size.0, size.1), *usage),
                };
                let usage = match engine_usage {
                    orbis_engine::assets::texture_asset::TextureUsage::Albedo => {
                        crate::editor::TextureUsage::Albedo
                    }
                    orbis_engine::assets::texture_asset::TextureUsage::Normal => {
                        crate::editor::TextureUsage::Normal
                    }
                    orbis_engine::assets::texture_asset::TextureUsage::MetallicRoughness => {
                        crate::editor::TextureUsage::MetallicRoughness
                    }
                    orbis_engine::assets::texture_asset::TextureUsage::Emissive => {
                        crate::editor::TextureUsage::Emissive
                    }
                    orbis_engine::assets::texture_asset::TextureUsage::Occlusion => {
                        crate::editor::TextureUsage::Occlusion
                    }
                    orbis_engine::assets::texture_asset::TextureUsage::Transmission => {
                        crate::editor::TextureUsage::Transmission
                    }
                    orbis_engine::assets::texture_asset::TextureUsage::Volume => {
                        crate::editor::TextureUsage::Volume
                    }
                    orbis_engine::assets::texture_asset::TextureUsage::HDR16
                    | orbis_engine::assets::texture_asset::TextureUsage::HDR32 => {
                        crate::editor::TextureUsage::Hdr
                    }
                };
                TextureData {
                    id: TextureId::from_raw(id.raw()),
                    name,
                    usage,
                }
            })
            .collect()
    }

    pub(crate) fn ibl_data(&self) -> Vec<IblData> {
        self.asset_store
            .ibls
            .iter()
            .map(|(id, asset)| {
                let name = asset
                    .path
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or("IBL")
                    .to_owned();
                IblData {
                    id: IblId::from_raw(id.raw()),
                    texture: TextureId::from_raw(asset.hrd_id.raw()),
                    name,
                    selected: self.selected_ibl == Some(id),
                }
            })
            .collect()
    }

    pub(crate) fn editor_settings(&self) -> EditorSettingsData {
        let (near, far) = self.camera.get_near_far();
        EditorSettingsData {
            light_enable: self.globals.light_enable,
            ibl_enable: self.globals.ibl_enable,
            skybox_enable: self.globals.skybox_enable,
            skybox_enable_blur: self.globals.skybox_enable_blur,
            axis_enable: self.globals.axis_enable,
            bbox_enable: self.globals.bbox_enable,
            bbox_axis_aligned: self.globals.bbox_axis_aligned,
            mips_cp: self.globals.mips_cp,
            env_rotation: self.globals.env_rotation,
            debug_code: self.globals.debug_code,
            exposure: self.globals.exposure,
            ibl_intensity: self.globals.ibl_intensity,
            tonemap_filter: self.globals.tonemap_filter,
            camera_fov: self.camera.get_fov(),
            camera_distance: self.camera.get_distance(),
            camera_near: near,
            camera_far: far,
        }
    }

    pub(crate) fn scene_settings(&self) -> SceneSettingsData {
        let recent = self
            .settings
            .recent_files
            .iter()
            .map(|recent| {
                (
                    recent.name.clone(),
                    recent.resolved_path().to_string_lossy().into_owned(),
                )
            })
            .collect();
        SceneSettingsData {
            recent,
            current_file: self
                .current_scene
                .filename
                .as_ref()
                .map(std::path::PathBuf::from),
            scene_directory: orbis_engine::asset_path("scenes"),
        }
    }
}

fn material_desc_from_engine(
    source: &orbis_engine::assets::material_desc::MaterialDesc,
) -> MaterialDesc {
    use AppMaterialTextureSlot as A;
    use orbis_engine::assets::material_desc::MaterialTextureSlot as E;

    let mut desc = MaterialDesc {
        name: source.name.clone(),
        alpha_mode: match source.alpha_mode {
            orbis_engine::assets::material_desc::AlphaMode::Opaque => AppAlphaMode::Opaque,
            orbis_engine::assets::material_desc::AlphaMode::Mask { alpha_cutoff } => {
                AppAlphaMode::Mask { alpha_cutoff }
            }
            orbis_engine::assets::material_desc::AlphaMode::Blend => AppAlphaMode::Blend,
        },
        base_color_factor: source.base_color_factor.into(),
        emissive_factor: source.emissive_factor.into(),
        roughness_factor: source.roughness_factor,
        metallic_factor: source.metallic_factor,
        normal_scale: source.normal_scale,
        occlusion_strength: source.occlusion_strength,
        transmission: source.transmission.map(|value| AppTransmission {
            factor: value.factor,
        }),
        volume: source.volume.map(|value| AppVolume {
            thickness_factor: value.thickness_factor,
            attenuation_distance: value.attenuation_distance,
            attenuation_color: value.attenuation_color,
        }),
        ior: source.ior,
        sheen: source.sheen.map(|value| AppSheen {
            color_factor: value.color_factor,
            roughness_factor: value.roughness_factor,
        }),
        ..MaterialDesc::default()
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
        let texture = source
            .texture(engine_slot)
            .map(|texture| TextureId::from_raw(texture.raw()));
        let transform = source
            .uvtransform(engine_slot)
            .map(|value| AppTextureTransform {
                offset: value.offset,
                rotation: value.rotation,
                scale: value.scale,
            });
        desc.set_texture(
            texture,
            app_slot,
            source.texture_coord(engine_slot),
            transform,
        );
        desc.slot_set(app_slot, source.slot_get(engine_slot));
    }
    desc
}
