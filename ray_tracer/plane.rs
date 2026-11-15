//! The infinite plane shape (object space: `y = 0`, normal `+Y`).

use glam::Vec3;

use crate::material::Material;
use crate::ray::Ray;
use crate::shape::{HitRecord, Shape};
use crate::transform::Transform;

/// An infinite plane.
///
/// In object space this is the plane `y = 0` with normal `+Y`. Use the
/// `Transform` to move and tilt it. Planes are two-sided: the reported normal
/// always faces the ray.
pub struct Plane {
    transform: Transform,
    material: Material,
}

impl Plane {
    pub fn new(transform: Transform, material: Material) -> Self {
        Self {
            transform,
            material,
        }
    }

    /// Convenience constructor: a horizontal ground plane at height `y`.
    pub fn horizontal(y: f32, material: Material) -> Self {
        Self::new(
            Transform::from_translation(Vec3::new(0.0, y, 0.0)),
            material,
        )
    }
}

impl Shape for Plane {
    fn transform(&self) -> &Transform {
        &self.transform
    }

    fn material(&self) -> &Material {
        &self.material
    }

    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord<'_>> {
        let local = self.transform.ray_to_object(ray);

        // Solve origin.y + direction.y * t = 0.
        let direction_y = local.direction().y;

        // A ray parallel to the plane never hits it.
        if direction_y.abs() < 1e-8 {
            return None;
        }

        let t = -local.origin().y / direction_y;

        if t < t_min || t > t_max {
            return None;
        }

        let mut normal = self.transform.normal_to_world(Vec3::Y);

        // Two-sided: face the viewer.
        if normal.dot(ray.direction()) > 0.0 {
            normal = -normal;
        }

        Some(HitRecord {
            t,
            point: ray.at(t),
            normal,
            material: &self.material,
            uv: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < 0.00001,
            "Expected {expected}, but got {actual}"
        );
    }

    fn ground() -> Plane {
        Plane::horizontal(-1.0, Material::lambert(Vec3::splat(0.5)))
    }

    #[test]
    fn ray_hits_ground_plane_from_above() {
        let ray = Ray::new(Vec3::new(0.0, 4.0, 0.0), Vec3::NEG_Y);
        let plane = ground();
        let hit = plane.hit(&ray, 0.0, f32::INFINITY).unwrap();

        assert!((hit.t - 5.0).abs() < 0.00001);
        assert_vec3_approx(hit.point, Vec3::new(0.0, -1.0, 0.0));
        assert_vec3_approx(hit.normal, Vec3::Y);
    }

    #[test]
    fn normal_faces_the_ray_when_hit_from_below() {
        let ray = Ray::new(Vec3::new(0.0, -5.0, 0.0), Vec3::Y);
        let plane = ground();
        let hit = plane.hit(&ray, 0.0, f32::INFINITY).unwrap();

        assert_vec3_approx(hit.normal, Vec3::NEG_Y);
    }

    #[test]
    fn parallel_ray_misses() {
        let ray = Ray::new(Vec3::new(0.0, 2.0, 0.0), Vec3::X);

        assert!(ground().hit(&ray, 0.0, f32::INFINITY).is_none());
    }

    #[test]
    fn plane_behind_ray_or_outside_range_misses() {
        let away = Ray::new(Vec3::new(0.0, 4.0, 0.0), Vec3::Y);
        let toward = Ray::new(Vec3::new(0.0, 4.0, 0.0), Vec3::NEG_Y);

        assert!(ground().hit(&away, 0.0, f32::INFINITY).is_none());
        assert!(ground().hit(&toward, 0.0, 4.0).is_none());
    }

    #[test]
    fn rotated_plane_has_rotated_normal() {
        // Rotating 90 degrees about Z turns the +Y normal into -X.
        let plane = Plane::new(
            Transform::new(
                Vec3::new(3.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, std::f32::consts::FRAC_PI_2),
                Vec3::ONE,
            ),
            Material::lambert(Vec3::ONE),
        );
        let ray = Ray::new(Vec3::ZERO, Vec3::X);
        let hit = plane.hit(&ray, 0.0, f32::INFINITY).unwrap();

        assert!((hit.t - 3.0).abs() < 0.00001);
        assert_vec3_approx(hit.normal, Vec3::NEG_X);
    }
}
