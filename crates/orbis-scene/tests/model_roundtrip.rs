use orbis_scene::{
    BoundingBox, MaterialAlphaMode, MaterialData, MeshData, MeshGeometry, MeshSubmesh,
    MeshVertexData, ModelData, NormalTextureData, TextureData, TextureReference,
    TextureTransformData,
};

#[test]
fn model_data_preserves_asset_data_and_local_references_after_roundtrip() {
    let model = ModelData {
        meshes: vec![MeshData {
            geometry: MeshGeometry {
                vertices: vec![MeshVertexData {
                    position: [1.0, 2.0, 3.0],
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    uv: [0.5, 0.5, 0.0, 0.0],
                }],
                indices: vec![0, 1, 2],
                bounds: BoundingBox {
                    min: [0.0; 3],
                    max: [1.0; 3],
                },
            },
            submeshes: vec![MeshSubmesh {
                index_range: [0, 3],
                material_index: 0,
            }],
        }],
        materials: vec![MaterialData {
            name: "Textured".to_string(),
            base_color_factor: [1.0; 4],
            alpha_mode: MaterialAlphaMode::Opaque,
            roughness_factor: 0.5,
            metallic_factor: 0.0,
            emissive_factor: [0.0; 3],
            base_color_texture: Some(TextureReference {
                texture_index: 0,
                tex_coord: 1,
                transform: Some(TextureTransformData {
                    offset: [0.25, 0.5],
                    rotation: 1.0,
                    scale: [2.0, 3.0],
                }),
            }),
            normal_texture: Some(NormalTextureData {
                reference: TextureReference {
                    texture_index: 0,
                    tex_coord: 0,
                    transform: None,
                },
                scale: 0.75,
            }),
            metallic_roughness_texture: None,
            occlusion_texture: None,
            emissive_texture: None,
            ior: None,
            sheen: None,
            transmission: None,
            volume: None,
        }],
        textures: vec![TextureData {
            pixels: vec![255, 0, 0, 255],
            size: (1, 1),
        }],
    };

    let serialized = ron::to_string(&model).unwrap();
    let deserialized: ModelData = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.meshes.len(), 1);
    assert_eq!(
        deserialized.meshes[0].geometry.vertices[0].position,
        [1.0, 2.0, 3.0]
    );
    assert_eq!(deserialized.meshes[0].geometry.indices, vec![0, 1, 2]);
    assert_eq!(deserialized.meshes[0].submeshes[0].material_index, 0);

    assert_eq!(deserialized.materials.len(), 1);
    assert_eq!(deserialized.materials[0].name, "Textured");
    assert_eq!(
        deserialized.materials[0]
            .base_color_texture
            .as_ref()
            .unwrap()
            .texture_index,
        0
    );
    assert_eq!(
        deserialized.materials[0]
            .normal_texture
            .as_ref()
            .unwrap()
            .scale,
        0.75
    );

    assert_eq!(deserialized.textures.len(), 1);
    assert_eq!(deserialized.textures[0].size, (1, 1));
    assert_eq!(deserialized.textures[0].pixels, vec![255, 0, 0, 255]);
}
