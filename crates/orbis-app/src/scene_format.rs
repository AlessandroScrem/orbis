use std::path::PathBuf;

use crate::ecs::components::{LightComponent as RuntimeLightComponent, TransformComponent};
use orbis_engine::BoundingBox as RuntimeBoundingBox;
use orbis_engine::assets::MeshVertexData as RuntimeMeshVertexData;

use orbis_scene::{AssetReference, LightComponent, Transform};

pub(crate) fn resolve_asset_reference(asset: &AssetReference) -> PathBuf {
    orbis_engine::asset_path(asset.path())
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

pub(crate) fn to_runtime_mesh(
    persistent: &orbis_scene::MeshData,
    material_ids: &[usize],
) -> Result<orbis_engine::assets::mesh_asset::MeshDesc, orbis_engine::assets::MeshError> {
    let vertices = persistent
        .geometry
        .vertices
        .iter()
        .map(to_runtime_mesh_vertex)
        .collect();
    let indices = persistent.geometry.indices.clone();
    let bounds = to_runtime_mesh_boundingbox(&persistent.geometry.bounds);
    let submeshes = persistent
        .submeshes
        .iter()
        .map(|submesh| orbis_engine::assets::SubMesh {
            index_range: submesh.index_range,
            material_id: material_ids[submesh.material_index],
        })
        .collect();

    Ok(orbis_engine::assets::mesh_asset::MeshDesc {
        vertices,
        indices,
        bounds,
        submeshes,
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
fn persistent_mesh_converts_to_runtime_mesh() {
    use orbis_engine::assets::{
        AssetStore, LoadedMaterial, LoadedMesh, LoadedScene, LoadedSubMesh, MeshVertexData,
        MeshDesc, register_scene,
    };

    let mut asset_store = AssetStore::default();

    let loaded = LoadedScene {
        meshes: vec![LoadedMesh {
            vertices: vec![
                MeshVertexData {
                    position: [0.0, 0.0, 0.0],
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    uv: [0.0, 0.0, 0.0, 0.0],
                },
                MeshVertexData {
                    position: [1.0, 0.0, 0.0],
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    uv: [1.0, 0.0, 0.0, 0.0],
                },
                MeshVertexData {
                    position: [0.0, 1.0, 0.0],
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    uv: [0.0, 1.0, 0.0, 0.0],
                },
            ],
            indices: vec![0, 1, 2],
            submeshes: vec![LoadedSubMesh {
                index_range: 0..3,
                material: 0,
            }],
            bounds: RuntimeBoundingBox {
                min: [0.0, 0.0, 0.0],
                max: [1.0, 1.0, 0.0],
            },
            name: "test-mesh".into(),
        }],
        materials: vec![LoadedMaterial::default()],
        name: "test-model".into(),
        ..Default::default()
    };

    let registered = register_scene(&mut asset_store, loaded).unwrap();
    let registered_mesh = asset_store.meshes.get(registered.meshes[0]).unwrap();
    let material_id = registered_mesh.desc.submeshes[0].material;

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
            material_index: 0,
        }],
    };

    let runtime: MeshDesc = to_runtime_mesh(&persistent, &[material_id]).unwrap();

    assert_eq!(runtime.vertices.len(), 3);
    assert_eq!(runtime.vertices[1].position, [1.0, 0.0, 0.0]);
    assert_eq!(runtime.indices, vec![0, 1, 2]);
    assert_eq!(runtime.bounds.min, [0.0, 0.0, 0.0]);
    assert_eq!(runtime.bounds.max, [1.0, 1.0, 0.0]);
    assert_eq!(runtime.submeshes.len(), 1);
    assert_eq!(runtime.submeshes[0].index_range, 0..3);
    assert_eq!(runtime.submeshes[0].material, material_id);
}

#[test]
fn asset_reference_resolves_relative_to_assets_directory() {
    let asset = AssetReference::new("models/cube/cube.gltf").unwrap();

    let path = resolve_asset_reference(&asset);

    assert!(path.is_file(), "Asset not found: {}", path.display());
}
