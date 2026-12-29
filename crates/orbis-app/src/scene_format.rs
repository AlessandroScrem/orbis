use std::path::PathBuf;

use crate::ecs::components::{
    CameraComponent as RuntimeCameraComponent, LightComponent as RuntimeLightComponent,
    TransformComponent,
};
use orbis_engine::BoundingBox as RuntimeBoundingBox;
use orbis_engine::assets::MeshVertexData as RuntimeMeshVertexData;

use orbis_scene::{AssetReference, LightComponent, Transform};

pub(crate) fn resolve_asset_reference(asset: &AssetReference) -> PathBuf {
    crate::asset_path(asset.path())
}

pub(crate) fn to_runtime_transform(transform: &Transform) -> TransformComponent {
    TransformComponent {
        position: transform.translation,
        rotation: transform.rotation,
        scale: transform.scale,
    }
}

pub(crate) fn to_persistent_transform(transform: &TransformComponent) -> orbis_scene::Transform {
    orbis_scene::Transform {
        translation: transform.position,
        rotation: transform.rotation,
        scale: transform.scale,
    }
}

pub(crate) fn to_runtime_camera(camera: &orbis_scene::CameraComponent) -> RuntimeCameraComponent {
    RuntimeCameraComponent {
        fov_y: camera.fov_y,
        near: camera.near,
        far: camera.far,
    }
}

pub(crate) fn to_persistent_camera(
    camera: &RuntimeCameraComponent,
) -> orbis_scene::CameraComponent {
    orbis_scene::CameraComponent {
        fov_y: camera.fov_y,
        near: camera.near,
        far: camera.far,
    }
}

pub(crate) fn to_runtime_light(light: &LightComponent) -> RuntimeLightComponent {
    RuntimeLightComponent {
        color: light.color,
        directional: light.directional,
        cast_shadow: light.cast_shadow,
        frustum: light.frustum,
    }
}

pub(crate) fn to_persistent_light(light: &RuntimeLightComponent) -> LightComponent {
    LightComponent {
        color: light.color,
        directional: light.directional,
        cast_shadow: light.cast_shadow,
        frustum: light.frustum,
    }
}

pub(crate) fn to_persistent_mesh_vertex(
    vertex: &RuntimeMeshVertexData,
) -> orbis_scene::MeshVertexData {
    orbis_scene::MeshVertexData {
        position: vertex.position,
        normal: vertex.normal,
        tangent: vertex.tangent,
        uv: vertex.uv,
    }
}

pub(crate) fn to_runtime_mesh_vertex(
    vertex: &orbis_scene::MeshVertexData,
) -> RuntimeMeshVertexData {
    RuntimeMeshVertexData {
        position: vertex.position,
        normal: vertex.normal,
        tangent: vertex.tangent,
        uv: vertex.uv,
    }
}

pub(crate) fn to_persistent_mesh_boundingbox(
    bounding_box: &RuntimeBoundingBox,
) -> orbis_scene::BoundingBox {
    orbis_scene::BoundingBox {
        min: bounding_box.min,
        max: bounding_box.max,
    }
}

pub(crate) fn to_runtime_mesh_boundingbox(
    bounding_box: &orbis_scene::BoundingBox,
) -> RuntimeBoundingBox {
    RuntimeBoundingBox {
        min: bounding_box.min,
        max: bounding_box.max,
    }
}

pub(crate) fn to_loaded_mesh(
    persistent: &orbis_scene::MeshData,
    name: String,
) -> orbis_engine::assets::LoadedMesh {
    orbis_engine::assets::LoadedMesh {
        vertices: persistent
            .geometry
            .vertices
            .iter()
            .map(to_runtime_mesh_vertex)
            .collect(),
        indices: persistent.geometry.indices.clone(),
        submeshes: persistent
            .submeshes
            .iter()
            .map(|submesh| orbis_engine::assets::LoadedSubMesh {
                index_range: submesh.index_range[0]..submesh.index_range[1],
                material: submesh.material_index,
            })
            .collect(),
        bounds: to_runtime_mesh_boundingbox(&persistent.geometry.bounds),
        name,
    }
}

fn to_loaded_texture_info(
    reference: &orbis_scene::TextureReference,
) -> orbis_engine::assets::loaded_scene::TextureInfo {
    use orbis_engine::assets::loaded_scene::{TextureInfo, TextureTransform};

    TextureInfo {
        image_index: reference.texture_index as usize,
        tex_coord: reference.tex_coord,
        transform: reference
            .transform
            .as_ref()
            .map(|transform| TextureTransform {
                offset: transform.offset,
                rotation: transform.rotation,
                scale: transform.scale,
            }),
    }
}

pub(crate) fn to_loaded_scene(
    model: orbis_scene::ModelData,
    name: String,
) -> orbis_engine::assets::LoadedScene {
    use orbis_engine::assets::loaded_scene::AlphaMode;
    use orbis_engine::assets::{LoadedMaterial, LoadedScene, LoadedTexture};

    let meshes = model
        .meshes
        .iter()
        .enumerate()
        .map(|(index, mesh)| to_loaded_mesh(mesh, format!("{name}/mesh_{index}")))
        .collect();

    let materials = model
        .materials
        .into_iter()
        .map(|material| LoadedMaterial {
            name: material.name,
            base_color_factor: material.base_color_factor,
            alpha_mode: match material.alpha_mode {
                orbis_scene::MaterialAlphaMode::Opaque => AlphaMode::Opaque,
                orbis_scene::MaterialAlphaMode::Blend => AlphaMode::Blend,
                orbis_scene::MaterialAlphaMode::Mask { alpha_cutoff } => {
                    AlphaMode::Mask { alpha_cutoff }
                }
            },
            roughness_factor: material.roughness_factor,
            metallic_factor: material.metallic_factor,
            emissive_factor: material.emissive_factor,
            base_texture: material
                .base_color_texture
                .as_ref()
                .map(to_loaded_texture_info),
            normal_texture: material
                .normal_texture
                .as_ref()
                .map(|texture| (to_loaded_texture_info(&texture.reference), texture.scale)),
            metallic_roughness_texture: material
                .metallic_roughness_texture
                .as_ref()
                .map(to_loaded_texture_info),
            occlusion_texture: material
                .occlusion_texture
                .as_ref()
                .map(|texture| (to_loaded_texture_info(&texture.reference), texture.strength)),
            emissive_texture: material
                .emissive_texture
                .as_ref()
                .map(to_loaded_texture_info),
            ior: material.ior,
            sheen: material
                .sheen
                .map(|sheen| orbis_engine::assets::loaded_scene::SheenExt {
                    color_factor: sheen.color_factor,
                    roughness_factor: sheen.roughness_factor,
                }),
            transmission: material.transmission.map(|transmission| {
                orbis_engine::assets::loaded_scene::TransmissionExt {
                    factor: transmission.factor,
                    texture: transmission.texture.as_ref().map(to_loaded_texture_info),
                }
            }),
            volume: material
                .volume
                .map(|volume| orbis_engine::assets::loaded_scene::VolumeExt {
                    thickness_factor: volume.thickness_factor,
                    attenuation_distance: volume.attenuation_distance,
                    attenuation_color: volume.attenuation_color,
                    thickness_texture: volume
                        .thickness_texture
                        .as_ref()
                        .map(to_loaded_texture_info),
                }),
        })
        .collect();

    let textures = model
        .textures
        .into_iter()
        .map(|texture| {
            Some(LoadedTexture {
                pixels: texture.pixels,
                size: texture.size,
            })
        })
        .collect();

    LoadedScene {
        meshes,
        materials,
        textures,
        nodes: Vec::new(),
        name,
    }
}

pub(crate) fn load_persistent_model(
    asset: &AssetReference,
) -> anyhow::Result<orbis_scene::ModelData> {
    let path = resolve_asset_reference(asset);

    let read_started = std::time::Instant::now();
    let contents = std::fs::read(&path)?;
    let read_elapsed = read_started.elapsed();

    let deserialize_started = std::time::Instant::now();
    let (model, format) = if orbis_scene::ModelData::is_binary(&contents) {
        (
            orbis_scene::ModelData::from_binary(&contents).map_err(anyhow::Error::msg)?,
            "binary",
        )
    } else {
        let text = std::str::from_utf8(&contents)?;
        (ron::from_str(text)?, "legacy RON")
    };
    let deserialize_elapsed = deserialize_started.elapsed();

    let texture_bytes: usize = model
        .textures
        .iter()
        .map(|texture| texture.pixels.len())
        .sum();
    let vertex_count: usize = model
        .meshes
        .iter()
        .map(|mesh| mesh.geometry.vertices.len())
        .sum();

    log::debug!(
        "Model load [{format}]: read {:.3} ms | deserialization {:.3} ms | file {:.2} MiB | textures {:.2} MiB ({} images) | {} meshes | {} vertices",
        read_elapsed.as_secs_f64() * 1000.0,
        deserialize_elapsed.as_secs_f64() * 1000.0,
        contents.len() as f64 / (1024.0 * 1024.0),
        texture_bytes as f64 / (1024.0 * 1024.0),
        model.textures.len(),
        model.meshes.len(),
        vertex_count,
    );

    Ok(model)
}

pub(crate) fn save_persistent_model(
    model: &orbis_scene::ModelData,
    path: impl AsRef<std::path::Path>,
) -> anyhow::Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, model.to_binary()?)?;
    Ok(())
}

fn to_persistent_texture_reference(
    info: &orbis_engine::assets::loaded_scene::TextureInfo,
) -> orbis_scene::TextureReference {
    orbis_scene::TextureReference {
        texture_index: info.image_index as u32,
        tex_coord: info.tex_coord,
        transform: info
            .transform
            .as_ref()
            .map(|transform| orbis_scene::TextureTransformData {
                offset: transform.offset,
                rotation: transform.rotation,
                scale: transform.scale,
            }),
    }
}

pub(crate) fn to_persistent_model(
    loaded: &orbis_engine::assets::LoadedScene,
) -> anyhow::Result<orbis_scene::ModelData> {
    use orbis_engine::assets::loaded_scene::AlphaMode;
    use orbis_scene::{
        MaterialAlphaMode, MaterialData, MeshData, MeshGeometry, MeshSubmesh, TextureData,
    };

    let meshes = loaded
        .meshes
        .iter()
        .map(|mesh| MeshData {
            geometry: MeshGeometry {
                vertices: mesh
                    .vertices
                    .iter()
                    .map(to_persistent_mesh_vertex)
                    .collect(),
                indices: mesh.indices.clone(),
                bounds: to_persistent_mesh_boundingbox(&mesh.bounds),
            },
            submeshes: mesh
                .submeshes
                .iter()
                .map(|submesh| MeshSubmesh {
                    index_range: [submesh.index_range.start, submesh.index_range.end],
                    material_index: submesh.material,
                })
                .collect(),
        })
        .collect();

    let materials = loaded
        .materials
        .iter()
        .map(|material| {
            let alpha_mode = match &material.alpha_mode {
                AlphaMode::Opaque => MaterialAlphaMode::Opaque,
                AlphaMode::Blend => MaterialAlphaMode::Blend,
                AlphaMode::Mask { alpha_cutoff } => MaterialAlphaMode::Mask {
                    alpha_cutoff: *alpha_cutoff,
                },
            };
            Ok(MaterialData {
                name: material.name.clone(),
                base_color_factor: material.base_color_factor,
                alpha_mode,
                roughness_factor: material.roughness_factor,
                metallic_factor: material.metallic_factor,
                emissive_factor: material.emissive_factor,
                base_color_texture: material
                    .base_texture
                    .as_ref()
                    .map(to_persistent_texture_reference),
                normal_texture: material.normal_texture.as_ref().map(|(info, scale)| {
                    orbis_scene::NormalTextureData {
                        reference: to_persistent_texture_reference(info),
                        scale: *scale,
                    }
                }),
                metallic_roughness_texture: material
                    .metallic_roughness_texture
                    .as_ref()
                    .map(to_persistent_texture_reference),
                occlusion_texture: material.occlusion_texture.as_ref().map(|(info, strength)| {
                    orbis_scene::OcclusionTextureData {
                        reference: to_persistent_texture_reference(info),
                        strength: *strength,
                    }
                }),
                emissive_texture: material
                    .emissive_texture
                    .as_ref()
                    .map(to_persistent_texture_reference),
                ior: material.ior,
                sheen: material.sheen.as_ref().map(|sheen| orbis_scene::SheenData {
                    color_factor: sheen.color_factor,
                    roughness_factor: sheen.roughness_factor,
                }),
                transmission: material.transmission.as_ref().map(|transmission| {
                    orbis_scene::TransmissionData {
                        factor: transmission.factor,
                        texture: transmission
                            .texture
                            .as_ref()
                            .map(to_persistent_texture_reference),
                    }
                }),
                volume: material
                    .volume
                    .as_ref()
                    .map(|volume| orbis_scene::VolumeData {
                        thickness_factor: volume.thickness_factor,
                        attenuation_distance: volume.attenuation_distance,
                        attenuation_color: volume.attenuation_color,
                        thickness_texture: volume
                            .thickness_texture
                            .as_ref()
                            .map(to_persistent_texture_reference),
                    }),
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;

    let textures = loaded
        .textures
        .iter()
        .map(|texture| {
            let texture = texture.as_ref().ok_or_else(|| {
                anyhow::anyhow!("Cannot persist a texture whose source image failed to load")
            })?;
            Ok(TextureData {
                pixels: texture.pixels.clone(),
                size: texture.size,
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;

    Ok(orbis_scene::ModelData {
        meshes,
        materials,
        textures,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persistent_transform_converts_to_runtime_transform() {
        let persistent = Transform {
            translation: [1.0, 2.0, 3.0],
            rotation: [0.1, 0.2, 0.3],
            scale: [2.0, 2.0, 2.0],
        };

        let runtime = to_runtime_transform(&persistent);

        assert_eq!(runtime.position, [1.0, 2.0, 3.0]);
        assert_eq!(runtime.rotation, [0.1, 0.2, 0.3]);
        assert_eq!(runtime.scale, [2.0, 2.0, 2.0]);
    }

    #[test]
    fn runtime_transform_converts_to_persistent_transform() {
        let runtime = TransformComponent {
            position: [1.0, 2.0, 3.0],
            rotation: [0.1, 0.2, 0.3],
            scale: [2.0, 2.0, 2.0],
        };

        let persistent = to_persistent_transform(&runtime);

        assert_eq!(persistent.translation, [1.0, 2.0, 3.0]);
        assert_eq!(persistent.rotation, [0.1, 0.2, 0.3]);
        assert_eq!(persistent.scale, [2.0, 2.0, 2.0]);
    }

    #[test]
    fn persistent_light_converts_to_runtime_light() {
        let persistent = LightComponent {
            color: [0.8, 0.6, 0.4],
            directional: true,
            cast_shadow: true,
            frustum: false,
        };

        let runtime = to_runtime_light(&persistent);

        assert_eq!(runtime.color, [0.8, 0.6, 0.4]);
        assert!(runtime.directional);
        assert!(runtime.cast_shadow);
        assert!(!runtime.frustum);
    }

    #[test]
    fn runtime_light_converts_to_persistent_light() {
        let runtime = RuntimeLightComponent {
            color: [0.8, 0.6, 0.4],
            directional: true,
            cast_shadow: true,
            frustum: false,
        };

        let persistent = to_persistent_light(&runtime);

        assert_eq!(persistent.color, [0.8, 0.6, 0.4]);
        assert!(persistent.directional);
        assert!(persistent.cast_shadow);
        assert!(!persistent.frustum);
    }

    #[test]
    fn runtime_mesh_vertex_converts_to_persistent_mesh_vertex() {
        let runtime = RuntimeMeshVertexData {
            position: [1.0, 2.0, 3.0],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv: [0.25, 0.75, 0.0, 0.0],
        };

        let persistent = to_persistent_mesh_vertex(&runtime);

        assert_eq!(persistent.position, runtime.position);
        assert_eq!(persistent.normal, runtime.normal);
        assert_eq!(persistent.tangent, runtime.tangent);
        assert_eq!(persistent.uv, runtime.uv);
    }

    #[test]
    fn persistent_mesh_vertex_convert_to_runtime_mesh_vertex() {
        let persistent = orbis_scene::MeshVertexData {
            position: [1.0, 2.0, 3.0],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv: [0.25, 0.75, 0.0, 0.0],
        };

        let runtime = to_runtime_mesh_vertex(&persistent);

        assert_eq!(runtime.position, persistent.position);
        assert_eq!(runtime.normal, persistent.normal);
        assert_eq!(runtime.tangent, persistent.tangent);
        assert_eq!(runtime.uv, persistent.uv);
    }

    #[test]
    fn runtime_mesh_boundingbox_to_persistent_mesh_boundingbox() {
        let runtime = RuntimeBoundingBox {
            min: [1.0, 2.0, 3.0],
            max: [4.0, 5.0, 6.0],
        };

        let persistent = to_persistent_mesh_boundingbox(&runtime);

        assert_eq!(persistent.min, runtime.min);
        assert_eq!(persistent.max, runtime.max);
    }

    #[test]
    fn persistent_mesh_boundingbox_converts_to_runtime_mesh_boundingbox() {
        let persistent = orbis_scene::BoundingBox {
            min: [1.0, 2.0, 3.0],
            max: [4.0, 5.0, 6.0],
        };

        let runtime = to_runtime_mesh_boundingbox(&persistent);

        assert_eq!(runtime.min, persistent.min);
        assert_eq!(runtime.max, persistent.max);
    }

    #[test]
    fn persistent_mesh_converts_to_loaded_mesh() {
        let persistent = orbis_scene::MeshData {
            geometry: orbis_scene::MeshGeometry {
                vertices: vec![
                    orbis_scene::MeshVertexData {
                        position: [0.0, 0.0, 0.0],
                        normal: [0.0, 1.0, 0.0],
                        tangent: [1.0, 0.0, 0.0, 1.0],
                        uv: [0.0, 0.0, 0.0, 0.0],
                    },
                    orbis_scene::MeshVertexData {
                        position: [1.0, 0.0, 0.0],
                        normal: [0.0, 1.0, 0.0],
                        tangent: [1.0, 0.0, 0.0, 1.0],
                        uv: [1.0, 0.0, 0.0, 0.0],
                    },
                    orbis_scene::MeshVertexData {
                        position: [0.0, 1.0, 0.0],
                        normal: [0.0, 1.0, 0.0],
                        tangent: [1.0, 0.0, 0.0, 1.0],
                        uv: [0.0, 1.0, 0.0, 0.0],
                    },
                ],
                indices: vec![0, 1, 2],
                bounds: orbis_scene::BoundingBox {
                    min: [0.0, 0.0, 0.0],
                    max: [1.0, 1.0, 0.0],
                },
            },
            submeshes: vec![orbis_scene::MeshSubmesh {
                index_range: [0, 3],
                material_index: 2,
            }],
        };

        let loaded = to_loaded_mesh(&persistent, "test-mesh".into());

        assert_eq!(loaded.name, "test-mesh");
        assert_eq!(loaded.vertices.len(), 3);
        assert_eq!(loaded.vertices[1].position, [1.0, 0.0, 0.0]);
        assert_eq!(loaded.indices, vec![0, 1, 2]);
        assert_eq!(loaded.bounds.min, [0.0, 0.0, 0.0]);
        assert_eq!(loaded.bounds.max, [1.0, 1.0, 0.0]);
        assert_eq!(loaded.submeshes.len(), 1);
        assert_eq!(loaded.submeshes[0].index_range, 0..3);
        assert_eq!(loaded.submeshes[0].material, 2);
    }

    #[test]
    fn asset_reference_resolves_relative_to_assets_directory() {
        let asset = AssetReference::new("models/cube/cube.gltf").unwrap();

        let path = resolve_asset_reference(&asset);

        assert!(path.is_file(), "Asset not found: {}", path.display());
    }

    #[test]
    fn persistent_model_converts_to_loaded_scene_preserving_local_references() {
        let model = orbis_scene::ModelData {
            meshes: vec![orbis_scene::MeshData {
                geometry: orbis_scene::MeshGeometry {
                    vertices: vec![orbis_scene::MeshVertexData {
                        position: [1.0, 2.0, 3.0],
                        normal: [0.0, 1.0, 0.0],
                        tangent: [1.0, 0.0, 0.0, 1.0],
                        uv: [0.5, 0.25, 0.0, 0.0],
                    }],
                    indices: vec![0, 1, 2],
                    bounds: orbis_scene::BoundingBox {
                        min: [0.0; 3],
                        max: [1.0; 3],
                    },
                },
                submeshes: vec![orbis_scene::MeshSubmesh {
                    index_range: [0, 3],
                    material_index: 0,
                }],
            }],
            materials: vec![orbis_scene::MaterialData {
                name: "TestMaterial".into(),
                base_color_factor: [0.8, 0.7, 0.6, 1.0],
                alpha_mode: orbis_scene::MaterialAlphaMode::Blend,
                roughness_factor: 0.4,
                metallic_factor: 0.2,
                emissive_factor: [0.1, 0.2, 0.3],
                base_color_texture: Some(orbis_scene::TextureReference {
                    texture_index: 0,
                    tex_coord: 1,
                    transform: Some(orbis_scene::TextureTransformData {
                        offset: [0.25, 0.5],
                        rotation: 1.0,
                        scale: [2.0, 3.0],
                    }),
                }),
                normal_texture: Some(orbis_scene::NormalTextureData {
                    reference: orbis_scene::TextureReference {
                        texture_index: 1,
                        tex_coord: 0,
                        transform: None,
                    },
                    scale: 0.75,
                }),
                metallic_roughness_texture: Some(orbis_scene::TextureReference {
                    texture_index: 2,
                    tex_coord: 1,
                    transform: None,
                }),
                occlusion_texture: Some(orbis_scene::OcclusionTextureData {
                    reference: orbis_scene::TextureReference {
                        texture_index: 3,
                        tex_coord: 0,
                        transform: None,
                    },
                    strength: 0.6,
                }),
                emissive_texture: Some(orbis_scene::TextureReference {
                    texture_index: 4,
                    tex_coord: 1,
                    transform: None,
                }),
                ior: Some(1.33),
                sheen: Some(orbis_scene::SheenData {
                    color_factor: Some([0.2, 0.4, 0.6]),
                    roughness_factor: Some(0.35),
                }),
                transmission: Some(orbis_scene::TransmissionData {
                    factor: 0.8,
                    texture: Some(orbis_scene::TextureReference {
                        texture_index: 5,
                        tex_coord: 1,
                        transform: None,
                    }),
                }),
                volume: Some(orbis_scene::VolumeData {
                    thickness_factor: 0.7,
                    attenuation_distance: 2.5,
                    attenuation_color: [0.9, 0.8, 0.7],
                    thickness_texture: Some(orbis_scene::TextureReference {
                        texture_index: 6,
                        tex_coord: 0,
                        transform: None,
                    }),
                }),
            }],
            textures: (0..7)
                .map(|index| orbis_scene::TextureData {
                    pixels: vec![index as u8, 128, 64, 255],
                    size: (1, 1),
                })
                .collect(),
        };

        let loaded = to_loaded_scene(model, "test-model".into());

        assert_eq!(loaded.name, "test-model");
        assert_eq!(loaded.meshes.len(), 1);
        assert_eq!(loaded.meshes[0].name, "test-model/mesh_0");
        assert_eq!(loaded.meshes[0].indices, vec![0, 1, 2]);
        assert_eq!(loaded.meshes[0].submeshes[0].material, 0);

        assert_eq!(loaded.materials.len(), 1);
        assert_eq!(loaded.materials[0].name, "TestMaterial");
        assert_eq!(loaded.materials[0].base_color_factor, [0.8, 0.7, 0.6, 1.0]);
        assert!(matches!(
            loaded.materials[0].alpha_mode,
            orbis_engine::assets::loaded_scene::AlphaMode::Blend
        ));

        let material = &loaded.materials[0];

        let base_color = material.base_texture.as_ref().unwrap();
        assert_eq!(base_color.image_index, 0);
        assert_eq!(base_color.tex_coord, 1);
        let transform = base_color.transform.as_ref().unwrap();
        assert_eq!(transform.offset, [0.25, 0.5]);
        assert_eq!(transform.rotation, 1.0);
        assert_eq!(transform.scale, [2.0, 3.0]);

        let (normal, normal_scale) = material.normal_texture.as_ref().unwrap();
        assert_eq!(normal.image_index, 1);
        assert_eq!(normal.tex_coord, 0);
        assert_eq!(*normal_scale, 0.75);

        let metallic_roughness = material.metallic_roughness_texture.as_ref().unwrap();
        assert_eq!(metallic_roughness.image_index, 2);
        assert_eq!(metallic_roughness.tex_coord, 1);

        let (occlusion, occlusion_strength) = material.occlusion_texture.as_ref().unwrap();
        assert_eq!(occlusion.image_index, 3);
        assert_eq!(occlusion.tex_coord, 0);
        assert_eq!(*occlusion_strength, 0.6);

        let emissive = material.emissive_texture.as_ref().unwrap();
        assert_eq!(emissive.image_index, 4);
        assert_eq!(emissive.tex_coord, 1);

        assert_eq!(material.ior, Some(1.33));
        let sheen = material.sheen.as_ref().unwrap();
        assert_eq!(sheen.color_factor, Some([0.2, 0.4, 0.6]));
        assert_eq!(sheen.roughness_factor, Some(0.35));
        let transmission = material.transmission.as_ref().unwrap();
        assert_eq!(transmission.factor, 0.8);
        assert_eq!(transmission.texture.as_ref().unwrap().image_index, 5);
        let volume = material.volume.as_ref().unwrap();
        assert_eq!(volume.thickness_factor, 0.7);
        assert_eq!(volume.attenuation_distance, 2.5);
        assert_eq!(volume.attenuation_color, [0.9, 0.8, 0.7]);
        assert_eq!(volume.thickness_texture.as_ref().unwrap().image_index, 6);

        let persisted = to_persistent_model(&loaded).unwrap();
        let persisted_material = &persisted.materials[0];
        assert_eq!(persisted_material.ior, Some(1.33));
        assert_eq!(
            persisted_material.sheen.as_ref().unwrap().color_factor,
            Some([0.2, 0.4, 0.6])
        );
        assert_eq!(
            persisted_material
                .transmission
                .as_ref()
                .unwrap()
                .texture
                .as_ref()
                .unwrap()
                .texture_index,
            5
        );
        assert_eq!(
            persisted_material
                .volume
                .as_ref()
                .unwrap()
                .thickness_texture
                .as_ref()
                .unwrap()
                .texture_index,
            6
        );

        assert_eq!(loaded.textures.len(), 7);
        for (index, texture) in loaded.textures.iter().enumerate() {
            let texture = texture.as_ref().unwrap();
            assert_eq!(texture.size, (1, 1));
            assert_eq!(texture.pixels, &[index as u8, 128, 64, 255]);
        }
    }

    #[test]
    fn demo_cube_loaded_scene_converts_to_persistent_model_without_external_references() {
        let loaded = crate::scene::demo_cube_scene();
        let model = to_persistent_model(&loaded).unwrap();

        assert_eq!(model.meshes.len(), 1);
        assert_eq!(model.meshes[0].geometry.vertices.len(), 24);
        assert_eq!(model.meshes[0].geometry.indices.len(), 36);
        assert_eq!(model.meshes[0].submeshes[0].material_index, 0);
        assert_eq!(model.materials.len(), 1);
        assert_eq!(model.materials[0].name, "Demo cube material");
        assert_eq!(
            model.materials[0]
                .base_color_texture
                .as_ref()
                .unwrap()
                .texture_index,
            0
        );
        assert_eq!(model.textures.len(), 1);
        assert!(!model.textures[0].pixels.is_empty());
    }

    #[test]
    fn persistent_cube_model_roundtrips_through_asset_file() {
        let model = to_persistent_model(&crate::scene::demo_cube_scene()).unwrap();
        let relative_path = format!("models/orbis-test-{}.orbis", uuid::Uuid::new_v4());
        let asset = AssetReference::new(relative_path).unwrap();
        let path = resolve_asset_reference(&asset);

        save_persistent_model(&model, &path).unwrap();
        assert!(orbis_scene::ModelData::is_binary(
            &std::fs::read(&path).unwrap()
        ));
        let loaded = load_persistent_model(&asset).unwrap();
        std::fs::remove_file(&path).unwrap();

        assert_eq!(loaded.meshes.len(), 1);
        assert_eq!(loaded.meshes[0].geometry.vertices.len(), 24);
        assert_eq!(loaded.meshes[0].geometry.indices.len(), 36);
        assert_eq!(loaded.materials.len(), 1);
        assert_eq!(loaded.textures.len(), 1);
        assert_eq!(loaded.textures[0].pixels, model.textures[0].pixels);
    }
    #[test]
    fn persistent_model_loader_keeps_legacy_ron_compatibility() {
        let legacy_ron = "(meshes:[],materials:[],textures:[(pixels:[255,0,127,255],size:(1,1))])";
        let relative_path = format!(
            "models/orbis-legacy-test-{}.orbis.ron",
            uuid::Uuid::new_v4()
        );
        let asset = AssetReference::new(relative_path).unwrap();
        let path = resolve_asset_reference(&asset);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, legacy_ron).unwrap();

        let loaded = load_persistent_model(&asset).unwrap();

        assert_eq!(loaded.textures[0].pixels, vec![255, 0, 127, 255]);
        assert_eq!(loaded.textures[0].size, (1, 1));
        std::fs::remove_file(path).unwrap();
    }
}
