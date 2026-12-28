use orbis_scene::{
    AssetReference, BoundingBox, CameraComponent, Component, Entity, LightComponent, MeshComponent,
    MeshData, MeshGeometry, MeshSubmesh, MeshVertexData, SceneDocument, SceneFileError, Transform,
};
use std::env::temp_dir;
use uuid::Uuid;

#[test]
fn scene_document_returns_io_error_when_file_does_not_exist() {
    let path = temp_dir().join(format!("orbis-missing-{}.ron", Uuid::new_v4()));

    assert!(matches!(
        SceneDocument::load_from_file(&path),
        Err(SceneFileError::Io(_))
    ));
}

#[test]
fn scene_document_can_be_serialized_and_deserialized() {
    let document = SceneDocument::new("Test Scene");

    let serialized = ron::to_string(&document).unwrap();
    let deserialized: SceneDocument = ron::from_str(&serialized).unwrap();

    let reserialized = ron::to_string(&deserialized).unwrap();

    assert_eq!(serialized, reserialized);
}

#[test]
fn scene_document_preserves_entity_hierarchy_after_roundtrip() {
    let mut document = SceneDocument::new("Test Scene");

    let parent = Entity::new("Parent");
    let child = Entity::new("Child");

    let parent_id = parent.id;
    let child_id = child.id;

    let mut child = child;
    child.parent = Some(parent_id);

    document.scene.entities.push(parent);
    document.scene.entities.push(child);

    let serialized = ron::to_string(&document).unwrap();
    let deserialized: SceneDocument = ron::from_str(&serialized).unwrap();

    let entities = &deserialized.scene.entities;

    assert_eq!(entities.len(), 2);
    assert_eq!(entities[0].id, parent_id);
    assert_eq!(entities[1].id, child_id);
    assert_eq!(entities[1].parent, Some(parent_id));
}

#[test]
fn scene_document_preserves_valid_hierarchy_after_roundtrip() {
    let mut document = SceneDocument::new("Test Scene");

    let parent = Entity::new("Parent");
    let mut child = Entity::new("Child");
    child.parent = Some(parent.id);

    document.scene.entities.push(parent);
    document.scene.entities.push(child);

    let serialized = ron::to_string(&document).unwrap();
    let deserialized: SceneDocument = ron::from_str(&serialized).unwrap();

    assert!(deserialized.scene.validate_hierarchy().is_ok());
}

#[test]
fn scene_document_preserves_invalid_hierarchy_after_roundtrip() {
    let mut document = SceneDocument::new("Test Scene");

    let mut child = Entity::new("Child");
    let missing_parent_id = uuid::Uuid::new_v4();
    child.parent = Some(missing_parent_id);

    let child_id = child.id;
    document.scene.entities.push(child);

    let serialized = ron::to_string(&document).unwrap();
    let deserialized: SceneDocument = ron::from_str(&serialized).unwrap();

    assert_eq!(
        deserialized.scene.validate_hierarchy(),
        Err(orbis_scene::HierarchyError::MissingParent {
            entity_id: child_id,
            parent_id: missing_parent_id,
        })
    );
}

#[test]
fn scene_document_can_be_saved_and_loaded_from_file() {
    let path = temp_dir().join(format!("orbis-scene-{}.ron", Uuid::new_v4()));

    let mut document = SceneDocument::new("Test Scene");

    let parent = Entity::new("Parent");
    let mut child = Entity::new("Child");
    child.parent = Some(parent.id);

    document.scene.entities.push(parent);
    document.scene.entities.push(child);

    document.save_to_file(&path).unwrap();

    let loaded = SceneDocument::load_from_file(&path).unwrap();

    assert_eq!(loaded.scene.name, "Test Scene");
    assert_eq!(loaded.scene.entities.len(), 2);
    assert!(loaded.scene.validate_hierarchy().is_ok());

    std::fs::remove_file(path).unwrap();
}

#[test]
fn scene_document_rejects_unsupported_format_version() {
    let path = temp_dir().join(format!("orbis-version-{}.ron", Uuid::new_v4()));

    let mut document = SceneDocument::new("Test Scene");
    document.format_version = 999;

    let serialized = ron::to_string(&document).unwrap();
    std::fs::write(&path, serialized).unwrap();

    let result = SceneDocument::load_from_file(&path);

    assert!(matches!(
        result,
        Err(SceneFileError::UnsupportedVersion(999))
    ));

    std::fs::remove_file(path).unwrap();
}

#[test]
fn scene_document_rejects_unsupported_format_version_when_saving() {
    let path = temp_dir().join(format!("orbis-version-{}.ron", Uuid::new_v4()));

    let mut document = SceneDocument::new("Test Scene");
    document.format_version = 999;

    assert!(matches!(
        document.save_to_file(&path),
        Err(SceneFileError::UnsupportedVersion(999))
    ));

    assert!(!path.exists());
}

#[test]
fn scene_file_error_implements_std_error() {
    fn assert_error<T: std::error::Error>() {}

    assert_error::<SceneFileError>();
}

#[test]
fn scene_document_rejects_malformed_file() {
    let path = temp_dir().join(format!("orbis-malformed-{}.ron", Uuid::new_v4()));

    std::fs::write(&path, "invalid ron {").unwrap();

    let result = SceneDocument::load_from_file(&path);

    assert!(matches!(result, Err(SceneFileError::Deserialization(_))));

    std::fs::remove_file(path).unwrap();
}

#[test]
fn scene_document_returns_io_error_when_saving_to_missing_directory() {
    let directory = temp_dir().join(format!("orbis-missing-{}", Uuid::new_v4()));
    let path = directory.join("scene.ron");

    let document = SceneDocument::new("Test Scene");

    assert!(matches!(
        document.save_to_file(&path),
        Err(SceneFileError::Io(_))
    ));

    assert!(!directory.exists());
}

#[test]
fn scene_document_does_not_overwrite_file_with_unsupported_version() {
    let path = temp_dir().join(format!("orbis-preserve-{}.ron", Uuid::new_v4()));

    let original_contents = "existing file contents";
    std::fs::write(&path, original_contents).unwrap();

    let mut document = SceneDocument::new("Test Scene");
    document.format_version = 999;

    assert!(matches!(
        document.save_to_file(&path),
        Err(SceneFileError::UnsupportedVersion(999))
    ));

    let contents = std::fs::read_to_string(&path).unwrap();

    assert_eq!(contents, original_contents);

    std::fs::remove_file(path).unwrap();
}

#[test]
fn asset_reference_preserves_path_after_roundtrip() {
    let reference = AssetReference::new("assets/meshes/cube").unwrap();

    let serialized = ron::to_string(&reference).unwrap();
    let deserialized: AssetReference = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.path(), "assets/meshes/cube");
}

#[test]
fn asset_reference_rejects_absolute_path() {
    let result = AssetReference::new("C:/models/cube");

    assert!(result.is_err());
}

#[test]
fn asset_reference_rejects_absolute_path_after_deserialization() {
    let serialized = r#"AssetReference(path:"C:/models/cube")"#;

    let result: Result<AssetReference, _> = ron::from_str(serialized);

    assert!(result.is_err());
}

#[test]
fn asset_reference_rejects_unc_path_after_deserialization() {
    let serialized = r#"AssetReference(path:"\\\\server\\share\\cube")"#;

    let result: Result<AssetReference, _> = ron::from_str(serialized);

    assert!(result.is_err());
}

#[test]
fn asset_reference_rejects_parent_directory_traversal() {
    let serialized = r#"AssetReferenceData(path:"../outside")"#;

    let result: Result<AssetReference, _> = ron::from_str(serialized);

    assert!(result.is_err());
}

#[test]
fn asset_reference_rejects_parent_directory_traversal_in_nested_path() {
    let result = AssetReference::new("assets/../outside");

    assert!(result.is_err());
}

#[test]
fn asset_reference_rejects_windows_parent_directory_traversal() {
    let result = AssetReference::new(r"assets\..\outside");

    assert!(result.is_err());
}

#[test]
fn asset_reference_accepts_filename_containing_double_dots() {
    let result = AssetReference::new("assets/model..backup");

    assert!(result.is_ok());
}

#[test]
fn transform_preserves_values_after_roundtrip() {
    let transform = Transform {
        translation: [1.0, 2.0, 3.0],
        rotation: [0.1, 0.2, 0.3],
        scale: [2.0, 2.0, 2.0],
    };

    let serialized = ron::to_string(&transform).unwrap();
    let deserialized: Transform = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.translation, [1.0, 2.0, 3.0]);
    assert_eq!(deserialized.rotation, [0.1, 0.2, 0.3]);
    assert_eq!(deserialized.scale, [2.0, 2.0, 2.0]);
}

#[test]
fn mesh_preserves_asset_reference_after_roundtrip() {
    let mesh = MeshComponent {
        asset: AssetReference::new("assets/meshes/cube").unwrap(),
        submesh_index: 0,
    };

    let serialized = ron::to_string(&mesh).unwrap();
    let deserialized: MeshComponent = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.asset.path(), "assets/meshes/cube");
    assert_eq!(deserialized.submesh_index, 0);
}

#[test]
fn light_preserves_values_after_roundtrip() {
    let light = LightComponent {
        color: [0.8, 0.6, 0.4],
        directional: true,
        cast_shadow: true,
        frustum: false,
    };

    let serialized = ron::to_string(&light).unwrap();
    let deserialized: LightComponent = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.color, [0.8, 0.6, 0.4]);
    assert_eq!(deserialized.directional, true);
    assert_eq!(deserialized.cast_shadow, true);
    assert_eq!(deserialized.frustum, false);
}

#[test]
fn camera_preserves_projection_values_after_roundtrip() {
    let camera = CameraComponent {
        fov_y: 1.0472,
        near: 0.1,
        far: 1000.0,
    };

    let serialized = ron::to_string(&camera).unwrap();
    let deserialized: CameraComponent = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.fov_y, 1.0472);
    assert_eq!(deserialized.near, 0.1);
    assert_eq!(deserialized.far, 1000.0);
}

#[test]
fn entity_preserves_all_components_after_roundtrip() {
    let mut entity = Entity::new("Test Entity");

    entity.components = vec![
        Component::Transform(Transform {
            translation: [1.0, 2.0, 3.0],
            rotation: [0.1, 0.2, 0.3],
            scale: [1.0, 1.0, 1.0],
        }),
        Component::Mesh(MeshComponent {
            asset: AssetReference::new("assets/meshes/cube").unwrap(),
            submesh_index: 0,
        }),
        Component::Light(LightComponent {
            color: [0.8, 0.6, 0.4],
            directional: true,
            cast_shadow: true,
            frustum: false,
        }),
        Component::Camera(CameraComponent {
            fov_y: 1.0472,
            near: 0.1,
            far: 1000.0,
        }),
    ];

    let serialized = ron::to_string(&entity).unwrap();
    let deserialized: Entity = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.id, entity.id);
    assert_eq!(deserialized.name, entity.name);
    assert_eq!(deserialized.components.len(), 4);

    match &deserialized.components[0] {
        Component::Transform(transform) => {
            assert_eq!(transform.translation, [1.0, 2.0, 3.0]);
            assert_eq!(transform.rotation, [0.1, 0.2, 0.3]);
            assert_eq!(transform.scale, [1.0, 1.0, 1.0]);
        }
        _ => panic!("Expected Transform component"),
    }

    match &deserialized.components[1] {
        Component::Mesh(mesh) => {
            assert_eq!(mesh.asset.path(), "assets/meshes/cube");
            assert_eq!(mesh.submesh_index, 0);
        }
        _ => panic!("Expected Mesh component"),
    }

    match &deserialized.components[2] {
        Component::Light(light) => {
            assert_eq!(light.color, [0.8, 0.6, 0.4]);
            assert!(light.directional);
            assert!(light.cast_shadow);
            assert!(!light.frustum);
        }
        _ => panic!("Expected Light component"),
    }

    match &deserialized.components[3] {
        Component::Camera(camera) => {
            assert_eq!(camera.fov_y, 1.0472);
            assert_eq!(camera.near, 0.1);
            assert_eq!(camera.far, 1000.0);
        }
        _ => panic!("Expected Camera component"),
    }
}

#[test]
fn model_data_preserves_multiple_meshes_after_roundtrip() {
    use orbis_scene::ModelData;

    let model = ModelData {
        meshes: vec![
            MeshData {
                geometry: MeshGeometry {
                    vertices: vec![MeshVertexData {
                        position: [1.0, 2.0, 3.0],
                        normal: [0.0, 1.0, 0.0],
                        tangent: [1.0, 0.0, 0.0, 1.0],
                        uv: [0.5, 0.5, 0.0, 0.0],
                    }],
                    indices: vec![0, 1, 2],
                    bounds: BoundingBox {
                        min: [0.0, 0.0, 0.0],
                        max: [1.0, 1.0, 1.0],
                    },
                },
                submeshes: vec![MeshSubmesh {
                    index_range: [0, 3],
                    material_index: 0,
                }],
            },
            MeshData {
                geometry: MeshGeometry {
                    vertices: vec![MeshVertexData {
                        position: [4.0, 5.0, 6.0],
                        normal: [0.0, 0.0, 1.0],
                        tangent: [1.0, 0.0, 0.0, 1.0],
                        uv: [1.0, 0.0, 0.0, 0.0],
                    }],
                    indices: vec![0, 1, 2],
                    bounds: BoundingBox {
                        min: [4.0, 5.0, 6.0],
                        max: [7.0, 8.0, 9.0],
                    },
                },
                submeshes: vec![MeshSubmesh {
                    index_range: [0, 3],
                    material_index: 1,
                }],
            },
        ],
        materials: vec![],
        textures: vec![],
    };

    let serialized = ron::to_string(&model).unwrap();
    let deserialized: ModelData = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.meshes.len(), 2);

    assert_eq!(deserialized.meshes[0].submeshes[0].index_range, [0, 3]);
    assert_eq!(deserialized.meshes[0].submeshes[0].material_index, 0);

    assert_eq!(deserialized.meshes[1].submeshes[0].index_range, [0, 3]);
    assert_eq!(deserialized.meshes[1].submeshes[0].material_index, 1);

    assert_eq!(
        deserialized.meshes[0].geometry.vertices[0].position,
        [1.0, 2.0, 3.0]
    );
    assert_eq!(
        deserialized.meshes[1].geometry.vertices[0].position,
        [4.0, 5.0, 6.0]
    );
}

#[test]
fn model_data_preserves_materials_and_mesh_references_after_roundtrip() {
    use orbis_scene::{MaterialAlphaMode, MaterialData, ModelData};

    let model = ModelData {
        meshes: vec![
            MeshData {
                geometry: MeshGeometry {
                    vertices: vec![],
                    indices: vec![],
                    bounds: BoundingBox {
                        min: [0.0; 3],
                        max: [0.0; 3],
                    },
                },
                submeshes: vec![MeshSubmesh {
                    index_range: [0, 3],
                    material_index: 0,
                }],
            },
            MeshData {
                geometry: MeshGeometry {
                    vertices: vec![],
                    indices: vec![],
                    bounds: BoundingBox {
                        min: [0.0; 3],
                        max: [0.0; 3],
                    },
                },
                submeshes: vec![MeshSubmesh {
                    index_range: [0, 3],
                    material_index: 1,
                }],
            },
        ],
        materials: vec![
            MaterialData {
                name: "Red".to_string(),
                base_color_factor: [1.0, 0.0, 0.0, 1.0],
                alpha_mode: MaterialAlphaMode::Opaque,
                roughness_factor: 0.5,
                metallic_factor: 0.0,
                emissive_factor: [0.0; 3],
                base_color_texture: None,
                normal_texture: None,
            },
            MaterialData {
                name: "Metal".to_string(),
                base_color_factor: [0.8, 0.8, 0.8, 1.0],
                alpha_mode: MaterialAlphaMode::Blend,
                roughness_factor: 0.2,
                metallic_factor: 1.0,
                emissive_factor: [0.1, 0.1, 0.1],
                base_color_texture: None,
                normal_texture: None,
            },
        ],
        textures: vec![],
    };

    let serialized = ron::to_string(&model).unwrap();
    let deserialized: ModelData = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.materials.len(), 2);

    assert_eq!(deserialized.materials[0].name, "Red");
    assert_eq!(
        deserialized.materials[0].base_color_factor,
        [1.0, 0.0, 0.0, 1.0]
    );
    assert_eq!(
        deserialized.materials[0].alpha_mode,
        MaterialAlphaMode::Opaque
    );

    assert_eq!(deserialized.materials[1].name, "Metal");
    assert_eq!(deserialized.materials[1].metallic_factor, 1.0);
    assert_eq!(
        deserialized.materials[1].alpha_mode,
        MaterialAlphaMode::Blend
    );

    assert_eq!(deserialized.meshes[0].submeshes[0].material_index, 0);
    assert_eq!(deserialized.meshes[1].submeshes[0].material_index, 1);
}

#[test]
fn model_data_preserves_texture_pixels_and_dimensions_after_roundtrip() {
    use orbis_scene::{ModelData, TextureData};

    let model = ModelData {
        meshes: vec![],
        materials: vec![],
        textures: vec![TextureData {
            pixels: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
            size: (2, 2),
        }],
    };

    let serialized = ron::to_string(&model).unwrap();
    let deserialized: ModelData = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.textures.len(), 1);
    assert_eq!(deserialized.textures[0].size, (2, 2));
    assert_eq!(deserialized.textures[0].pixels, model.textures[0].pixels);
}

#[test]
fn model_data_preserves_material_texture_reference_after_roundtrip() {
    use orbis_scene::{MaterialAlphaMode, MaterialData, ModelData, TextureData, TextureReference};

    let model = ModelData {
        meshes: vec![],
        materials: vec![MaterialData {
            name: "Textured".to_string(),
            base_color_factor: [1.0; 4],
            alpha_mode: MaterialAlphaMode::Opaque,
            roughness_factor: 0.5,
            metallic_factor: 0.0,
            emissive_factor: [0.0; 3],
            base_color_texture: Some(TextureReference {
                texture_index: 0,
                tex_coord: 0,
                transform: None,
            }),
            normal_texture: None,
        }],
        textures: vec![TextureData {
            pixels: vec![255, 0, 0, 255],
            size: (1, 1),
        }],
    };

    let serialized = ron::to_string(&model).unwrap();
    let deserialized: ModelData = ron::from_str(&serialized).unwrap();

    assert_eq!(
        deserialized.materials[0]
            .base_color_texture
            .as_ref()
            .unwrap()
            .texture_index,
        0
    );
}

#[test]
fn model_data_preserves_texture_coordinates_and_transform_after_roundtrip() {
    use orbis_scene::{
        MaterialAlphaMode, MaterialData, ModelData, TextureData, TextureReference,
        TextureTransformData,
    };

    let model = ModelData {
        meshes: vec![],
        materials: vec![
            MaterialData {
                name: "Transformed".to_string(),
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
                normal_texture: None,
            },
            MaterialData {
                name: "Default".to_string(),
                base_color_factor: [1.0; 4],
                alpha_mode: MaterialAlphaMode::Opaque,
                roughness_factor: 0.5,
                metallic_factor: 0.0,
                emissive_factor: [0.0; 3],
                base_color_texture: Some(TextureReference {
                    texture_index: 0,
                    tex_coord: 0,
                    transform: None,
                }),
                normal_texture: None,
            },
        ],
        textures: vec![TextureData {
            pixels: vec![255, 0, 0, 255],
            size: (1, 1),
        }],
    };

    let serialized = ron::to_string(&model).unwrap();
    let deserialized: ModelData = ron::from_str(&serialized).unwrap();

    let transformed = deserialized.materials[0]
        .base_color_texture
        .as_ref()
        .unwrap();

    assert_eq!(transformed.texture_index, 0);
    assert_eq!(transformed.tex_coord, 1);

    let transform = transformed.transform.as_ref().unwrap();
    assert_eq!(transform.offset, [0.25, 0.5]);
    assert_eq!(transform.rotation, 1.0);
    assert_eq!(transform.scale, [2.0, 3.0]);

    let default = deserialized.materials[1]
        .base_color_texture
        .as_ref()
        .unwrap();

    assert_eq!(default.tex_coord, 0);
    assert!(default.transform.is_none());
}

#[test]
fn model_data_preserves_normal_texture_and_scale_after_roundtrip() {
    use orbis_scene::{
        MaterialAlphaMode, MaterialData, ModelData, NormalTextureData,
        TextureData, TextureReference, TextureTransformData,
    };

    let model = ModelData {
        meshes: vec![],
        materials: vec![MaterialData {
            name: "NormalMapped".to_string(),
            base_color_factor: [1.0; 4],
            alpha_mode: MaterialAlphaMode::Opaque,
            roughness_factor: 0.5,
            metallic_factor: 0.0,
            emissive_factor: [0.0; 3],
            base_color_texture: None,
            normal_texture: Some(NormalTextureData {
                reference: TextureReference {
                    texture_index: 0,
                    tex_coord: 1,
                    transform: Some(TextureTransformData {
                        offset: [0.1, 0.2],
                        rotation: 0.5,
                        scale: [2.0, 2.0],
                    }),
                },
                scale: 0.75,
            }),
        }],
        textures: vec![TextureData {
            pixels: vec![128, 128, 255, 255],
            size: (1, 1),
        }],
    };

    let serialized = ron::to_string(&model).unwrap();
    let deserialized: ModelData = ron::from_str(&serialized).unwrap();

    let normal = deserialized.materials[0]
        .normal_texture
        .as_ref()
        .unwrap();

    assert_eq!(normal.reference.texture_index, 0);
    assert_eq!(normal.reference.tex_coord, 1);
    assert_eq!(normal.scale, 0.75);

    let transform = normal.reference.transform.as_ref().unwrap();
    assert_eq!(transform.offset, [0.1, 0.2]);
    assert_eq!(transform.rotation, 0.5);
    assert_eq!(transform.scale, [2.0, 2.0]);
}
