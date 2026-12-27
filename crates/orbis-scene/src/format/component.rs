use super::transform::Transform;

struct MeshComponent {}
struct LightComponent {}
struct CameraComponent {}

pub enum Component {
    Transform(Transform),
    Mesh(MeshComponent),
    Light(LightComponent),
    Camera(CameraComponent),
}