//! The shape abstraction: the `Shape` trait and the `HitRecord` it returns.
//!
//! To add a new shape type, implement `Shape` for it. The scene and shader
//! only ever see `dyn Shape` and `HitRecord`, never the concrete type.

use glam::Vec3;

use crate::material::Material;
use crate::ray::Ray;
use crate::transform::Transform;

/// Everything the shader needs to know about a ray/shape intersection.
pub struct HitRecord<'a> {
    /// Ray parameter of the hit: `point == ray.at(t)`.
    pub t: f32,
    /// World-space hit point.
    pub point: Vec3,
    /// Unit world-space surface normal. It always faces the side the ray
    /// came from for two-sided shapes such as planes.
    pub normal: Vec3,
    /// Material of the shape that was hit.
    pub material: &'a Material,
    /// Texture coordinates `(u, v)` of the hit, each in `0..=1`, for shapes
    /// that can be textured (the sphere). `None` for shapes with no mapping;
    /// the shader then uses the material's plain diffuse color.
    pub uv: Option<(f32, f32)>,
}

/// A renderable shape.
///
/// Every shape has a `Transform` (translation, rotation, scale) and a
/// `Material`. Each implementation supplies its own `hit` method. A scene
/// stores `Box<dyn Shape>` so that different shape types can be mixed freely.
/// Shapes must be 'Sync' so that the renderer can test them from several threads
pub trait Shape: Sync {
    fn transform(&self) -> &Transform;

    fn material(&self) -> &Material;

    /// Intersects the world-space `ray` with the shape.
    ///
    /// Returns the nearest hit whose `t` lies in `t_min..=t_max`, or `None`.
    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord<'_>>;
}
