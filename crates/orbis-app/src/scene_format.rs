use crate::ecs::components::TransformComponent;
use orbis_scene::Transform;

pub(crate) fn to_runtime_transform(
    transform: &orbis_scene::Transform,
) -> TransformComponent {
    TransformComponent {
        position: transform.translation,
        rotation: transform.rotation,
        scale: transform.scale,
    }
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