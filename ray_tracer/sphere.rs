//! The sphere shape.
//!
//! Intersection solves a quadratic against the unit sphere in object space;
//! the transform supplies position and radius.

use glam::Vec3;

use crate::material::Material;
use crate::ray::Ray;
use crate::shape::{HitRecord, Shape};
use crate::transform::Transform;

/// A sphere.
///
/// In object space this is the unit sphere at the origin. Its position, size
/// (and even an ellipsoidal squash) come from its `Transform`.
pub struct Sphere {
    transform: Transform,
    material: Material,
}

impl Sphere {
    pub fn new(transform: Transform, material: Material) -> Self {
        Self {
            transform,
            material,
        }
    }

    /// Convenience constructor: a sphere with a center and radius.
    pub fn with_radius(radius: f32, center: Vec3, material: Material) -> Self {
        assert!(radius > 0.0, "Sphere radius must be positive");

        Self::new(
            Transform::new(center, Vec3::ZERO, Vec3::splat(radius)),
            material,
        )
    }

    /// Finds the forward intersections between a world-space ray and this
    /// sphere.
    ///
    /// The returned values are ray parameters `t` (valid for the world-space
    /// ray, because object-space rays keep the same `t`). Only `t >= 0` is
    /// returned, sorted from nearest to farthest.
    pub fn intersect(&self, ray: &Ray) -> Vec<f32> {
        let local = self.transform.ray_to_object(ray);

        // Substitute p(t) = origin + direction * t into |p|^2 = 1.
        let origin = local.origin();
        let direction = local.direction();

        let a = direction.dot(direction);
        let b = 2.0 * origin.dot(direction);
        let c = origin.dot(origin) - 1.0;

        let discriminant = b * b - 4.0 * a * c;

        // A negative discriminant means the ray misses the sphere.
        if discriminant < 0.0 {
            return Vec::new();
        }

        let sqrt_discriminant = discriminant.sqrt();
        let denominator = 2.0 * a;
        let near_t = (-b - sqrt_discriminant) / denominator;
        let far_t = (-b + sqrt_discriminant) / denominator;

        let mut intersections = Vec::with_capacity(2);

        if near_t >= 0.0 {
            intersections.push(near_t);
        }

        // For a tangent, near_t and far_t are equal. Avoid returning the
        // same intersection twice.
        if far_t >= 0.0 && (far_t - near_t).abs() > f32::EPSILON {
            intersections.push(far_t);
        }

        intersections
    }

    /// Returns the nearest forward intersection, if one exists.
    pub fn nearest_intersection(&self, ray: &Ray) -> Option<f32> {
        self.intersect(ray).into_iter().next()
    }
}

impl Shape for Sphere {
    fn transform(&self) -> &Transform {
        &self.transform
    }

    fn material(&self) -> &Material {
        &self.material
    }

    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord<'_>> {
        // The near root may be rejected by `t_min` (e.g. a shadow ray leaving
        // the surface) while the far root is still valid, so try both.
        let t = self
            .intersect(ray)
            .into_iter()
            .find(|&t| t >= t_min && t <= t_max)?;

        // On the unit sphere the normal is the object-space hit point itself.
        let object_point = self.transform.ray_to_object(ray).at(t);

        Some(HitRecord {
            t,
            point: ray.at(t),
            normal: self.transform.normal_to_world(object_point),
            material: &self.material,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_approx(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.000001,
            "Expected {expected}, but got {actual}"
        );
    }

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < 0.00001,
            "Expected {expected}, but got {actual}"
        );
    }

    fn test_sphere() -> Sphere {
        Sphere::with_radius(1.0, Vec3::ZERO, Material::lambert(Vec3::new(1.0, 0.0, 0.0)))
    }

    #[test]
    fn ray_misses_sphere() {
        let sphere = test_sphere();
        let ray = Ray::new(Vec3::new(0.0, 2.0, 0.0), Vec3::NEG_Z);

        assert!(sphere.intersect(&ray).is_empty());
        assert!(sphere.hit(&ray, 0.0, f32::INFINITY).is_none());
    }

    #[test]
    fn ray_hits_sphere_twice() {
        let sphere = test_sphere();
        let ray = Ray::new(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z);
        let intersections = sphere.intersect(&ray);

        assert_eq!(intersections.len(), 2);
        assert_approx(intersections[0], 4.0);
        assert_approx(intersections[1], 6.0);
    }

    #[test]
    fn tangent_ray_hits_sphere_once() {
        let sphere = test_sphere();
        let ray = Ray::new(Vec3::new(1.0, 0.0, 5.0), Vec3::NEG_Z);
        let intersections = sphere.intersect(&ray);

        assert_eq!(intersections.len(), 1);
        assert_approx(intersections[0], 5.0);
    }

    #[test]
    fn ray_starting_inside_sphere_returns_forward_intersection() {
        let sphere = test_sphere();
        let ray = Ray::new(Vec3::ZERO, Vec3::Z);

        assert_eq!(sphere.intersect(&ray).len(), 1);
        assert_eq!(sphere.nearest_intersection(&ray), Some(1.0));
    }

    #[test]
    fn hit_reports_point_and_outward_normal() {
        let sphere = test_sphere();
        let ray = Ray::new(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z);
        let hit = sphere.hit(&ray, 0.0, f32::INFINITY).unwrap();

        assert_approx(hit.t, 4.0);
        assert_vec3_approx(hit.point, Vec3::Z);
        assert_vec3_approx(hit.normal, Vec3::Z);
    }

    #[test]
    fn translated_and_scaled_sphere_hits_correctly() {
        let sphere = Sphere::with_radius(
            2.0,
            Vec3::new(1.0, 2.0, -10.0),
            Material::lambert(Vec3::ONE),
        );
        let ray = Ray::new(Vec3::new(1.0, 2.0, 0.0), Vec3::NEG_Z);
        let hit = sphere.hit(&ray, 0.0, f32::INFINITY).unwrap();

        assert_approx(hit.t, 8.0);
        assert_vec3_approx(hit.point, Vec3::new(1.0, 2.0, -8.0));
        assert_vec3_approx(hit.normal, Vec3::Z);
        // The hit point lies exactly one radius from the center.
        assert_approx((hit.point - Vec3::new(1.0, 2.0, -10.0)).length(), 2.0);
    }

    #[test]
    fn hit_respects_t_range() {
        let sphere = test_sphere();
        let ray = Ray::new(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z);

        // Near root (4) excluded -> far root (6) is returned.
        assert_approx(sphere.hit(&ray, 5.0, f32::INFINITY).unwrap().t, 6.0);
        // Both roots excluded.
        assert!(sphere.hit(&ray, 0.0, 3.0).is_none());
    }
}
