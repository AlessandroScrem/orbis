use std::collections::{HashMap, HashSet};

use legion::{Entity, EntityStore, World};

use crate::ecs::components::{
    BoundingBoxComponent, GlobalModelComponent, Hidden, HierarchyComponent, LightComponent,
    MeshComponent,
};
use crate::ecs::entity_id::EntityRawU64;
use crate::globals::Globals;
use orbis_engine::{
    math::Vec4,
    renderer::{
        BboxRenderObject, LightRenderObject, MeshRenderObject, RenderObjectId, RenderObjects,
        RenderSettings,
    },
};

/// Extracts application ECS state into renderer-facing data. The renderer never queries
/// Legion or depends on application component types.
pub(crate) fn build_render_objects(world: &World, globals: &Globals) -> RenderObjects {
    let mut visibility = HashMap::new();
    RenderObjects {
        meshes: extract_meshes(world, &mut visibility),
        lights: extract_lights(world, &mut visibility),
        bboxes: extract_bboxes(world, globals.bbox_enable, &mut visibility),
        settings: RenderSettings {
            mips_cp: globals.mips_cp,
            light_enable: globals.light_enable,
            ibl_enable: globals.ibl_enable,
            skybox_enable: globals.skybox_enable,
            skybox_enable_blur: globals.skybox_enable_blur,
            env_rotation: globals.env_rotation,
            exposure: globals.exposure,
            ibl_intensity: globals.ibl_intensity,
            tonemap_filter: globals.tonemap_filter,
            axis_enable: globals.axis_enable,
            bbox_axis_aligned: globals.bbox_axis_aligned,
            debug_code: globals.debug_code,
        },
    }
}

fn is_hidden_cached(world: &World, entity: Entity, cache: &mut HashMap<Entity, bool>) -> bool {
    if let Some(hidden) = cache.get(&entity) {
        return *hidden;
    }

    let mut path = Vec::new();
    let mut visited = HashSet::new();
    let mut current = Some(entity);
    let mut hidden = false;

    while let Some(current_entity) = current {
        if let Some(cached) = cache.get(&current_entity) {
            hidden = *cached;
            break;
        }
        if !visited.insert(current_entity) {
            hidden = false;
            break;
        }
        path.push(current_entity);

        let Ok(entry) = world.entry_ref(current_entity) else {
            hidden = false;
            break;
        };
        if entry.get_component::<Hidden>().is_ok() {
            hidden = true;
            break;
        }
        current = entry
            .get_component::<HierarchyComponent>()
            .ok()
            .and_then(|hierarchy| hierarchy.parent);
    }

    for entity in path {
        cache.insert(entity, hidden);
    }
    hidden
}

fn extract_meshes(world: &World, visibility: &mut HashMap<Entity, bool>) -> Vec<MeshRenderObject> {
    use legion::IntoQuery;
    let mut query = <(Entity, &MeshComponent, &GlobalModelComponent)>::query();
    query
        .iter(world)
        .filter_map(|(entity, mesh, transform)| {
            (!is_hidden_cached(world, *entity, visibility)).then_some(MeshRenderObject {
                id: RenderObjectId(entity.as_raw_u64()),
                mesh: mesh.handle,
                transform: transform.mat,
            })
        })
        .collect()
}

fn extract_lights(world: &World, visibility: &mut HashMap<Entity, bool>) -> Vec<LightRenderObject> {
    use legion::IntoQuery;
    let mut query = <(Entity, &LightComponent, &GlobalModelComponent)>::query();
    query
        .iter(world)
        .filter_map(|(entity, light, transform)| {
            if is_hidden_cached(world, *entity, visibility) {
                return None;
            }
            let position: [f32; 3] = (transform.mat * Vec4::new(0.0, 0.0, 0.0, 1.0))
                .truncate()
                .into();
            let position = position.into();
            Some(LightRenderObject {
                id: RenderObjectId(entity.as_raw_u64()),
                color: light.color,
                directional: light.directional,
                cast_shadow: light.cast_shadow,
                frustum: light.frustum,
                position,
            })
        })
        .collect()
}

fn extract_bboxes(
    world: &World,
    enabled: bool,
    visibility: &mut HashMap<Entity, bool>,
) -> Vec<BboxRenderObject> {
    if !enabled {
        return Vec::new();
    }
    use legion::IntoQuery;
    let mut query = <(Entity, &BoundingBoxComponent, &GlobalModelComponent)>::query();
    query
        .iter(world)
        .filter_map(|(entity, bbox, transform)| {
            (!is_hidden_cached(world, *entity, visibility)).then_some(BboxRenderObject {
                id: RenderObjectId(entity.as_raw_u64()),
                local_bounds: bbox.bounding_box.clone(),
                global_bounds: bbox.global_bounding_box.clone(),
                transform: transform.mat,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::components::{
        BoundingBoxComponent, HierarchyComponent, TagComponent, TransformComponent,
    };
    use orbis_engine::{BoundingBox, assets::MeshId};

    #[test]
    fn extracts_mesh_light_and_bounds_as_renderer_data() {
        let mut world = World::default();
        let bounds = BoundingBox::from(([-1.0; 3], [1.0; 3]));
        let mesh = world.push((
            MeshComponent {
                handle: MeshId::new(7),
            },
            GlobalModelComponent::default(),
            BoundingBoxComponent {
                bounding_box: bounds.clone(),
                global_bounding_box: bounds,
            },
        ));
        let light = world.push((LightComponent::default(), GlobalModelComponent::default()));
        let _tag = world.push((TagComponent::default(), TransformComponent::default()));

        let globals = Globals {
            bbox_enable: true,
            ..Globals::default()
        };
        let objects = build_render_objects(&world, &globals);

        assert_eq!(objects.meshes.len(), 1);
        assert_eq!(objects.meshes[0].id, RenderObjectId(mesh.as_raw_u64()));
        assert_eq!(objects.meshes[0].mesh, MeshId::new(7));
        assert_eq!(objects.lights.len(), 1);
        assert_eq!(objects.lights[0].id, RenderObjectId(light.as_raw_u64()));
        assert_eq!(objects.bboxes.len(), 1);
        assert_eq!(objects.bboxes[0].id, RenderObjectId(mesh.as_raw_u64()));
    }

    #[test]
    fn hidden_parent_excludes_descendant_renderables() {
        let mut world = World::default();
        let parent = world.push((HierarchyComponent::default(), Hidden));
        let child = world.push((
            HierarchyComponent {
                parent: Some(parent),
                children: Vec::new(),
            },
            MeshComponent {
                handle: MeshId::new(1),
            },
            GlobalModelComponent::default(),
        ));

        let objects = build_render_objects(&world, &Globals::default());
        assert!(objects.meshes.is_empty());
        assert_ne!(parent.as_raw_u64(), child.as_raw_u64());
    }
}
