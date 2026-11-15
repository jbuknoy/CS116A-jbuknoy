//! The sphere shape.
//!
//! Intersection solves a quadratic against the unit sphere in object space;
//! the transform supplies position and radius. Every hit also reports `(u, v)`
//! texture coordinates (see `sphere_uv`) so a `Material` with a texture can
//! wrap an image around the sphere.

use std::f32::consts::{PI, TAU};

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

    /// Solves the ray/unit-sphere quadratic for an *object-space* ray.
    ///
    /// Returns the two roots `(near, far)` with `near <= far` (equal for a
    /// tangent ray), or `None` if the ray misses. Nothing is allocated, which
    /// matters when a scene holds hundreds of spheres.
    fn solve(local: &Ray) -> Option<(f32, f32)> {
        // Substitute p(t) = origin + direction * t into |p|^2 = 1.
        let origin = local.origin();
        let direction = local.direction();

        let a = direction.dot(direction);
        let b = 2.0 * origin.dot(direction);
        let c = origin.dot(origin) - 1.0;

        let discriminant = b * b - 4.0 * a * c;

        // A negative discriminant means the ray misses the sphere.
        if discriminant < 0.0 {
            return None;
        }

        let sqrt_discriminant = discriminant.sqrt();
        let denominator = 2.0 * a;

        Some((
            (-b - sqrt_discriminant) / denominator,
            (-b + sqrt_discriminant) / denominator,
        ))
    }

    /// Finds the forward intersections between a world-space ray and this
    /// sphere.
    ///
    /// The returned values are ray parameters `t` (valid for the world-space
    /// ray, because object-space rays keep the same `t`). Only `t >= 0` is
    /// returned, sorted from nearest to farthest.
    pub fn intersect(&self, ray: &Ray) -> Vec<f32> {
        let local = self.transform.ray_to_object(ray);

        let Some((near_t, far_t)) = Self::solve(&local) else {
            return Vec::new();
        };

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
        let local = self.transform.ray_to_object(ray);
        let (near_t, far_t) = Self::solve(&local)?;

        // The near root may be rejected by `t_min` (e.g. a shadow ray leaving
        // the surface) while the far root is still valid, so try both.
        let in_range = |t: f32| t >= t_min && t <= t_max;
        let t = if in_range(near_t) {
            near_t
        } else if in_range(far_t) {
            far_t
        } else {
            return None;
        };

        // On the unit sphere the normal is the object-space hit point itself,
        // and the same point gives the texture coordinates.
        let object_point = local.at(t);

        Some(HitRecord {
            t,
            point: ray.at(t),
            normal: self.transform.normal_to_world(object_point),
            material: &self.material,
            uv: Some(sphere_uv(object_point)),
        })
    }
}

/// Texture coordinates `(u, v)` for a point on the unit sphere (object space).
///
/// Two angles describe a point on a sphere:
///
/// * `alpha` (azimuth): the angle around the vertical Y axis, measured from
///   the +Z axis toward +X, from `-PI` to `PI`.
/// * `theta` (polar angle): the angle down from the north pole (+Y), from
///   `0` at the top to `PI` at the bottom.
///
/// Scaling those to `0..=1` gives the texture coordinates:
///
/// ```text
/// u = 0.5 + alpha / (2 PI)     left to right across the image
/// v = 1 - theta / PI           bottom (south pole) to top (north pole)
/// ```
///
/// On an Earth map, `+Z` is longitude 0 (u = 0.5, the middle of the image)
/// and east (`+X`) is to the right when the sphere is viewed from `+Z`, so
/// the continents are not mirrored and north is up. The `Transform` can
/// rotate the sphere to show any other side or to tilt the axis, because the
/// point is converted to object space first.
pub fn sphere_uv(point: Vec3) -> (f32, f32) {
    // Re-normalize: floating-point error leaves the point a hair off the
    // surface, and acos needs an input in -1..=1.
    let p = point.normalize();

    let alpha = p.x.atan2(p.z);
    let theta = p.y.clamp(-1.0, 1.0).acos();

    (0.5 + alpha / TAU, 1.0 - theta / PI)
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

    #[test]
    fn sphere_uv_of_the_axes_points() {
        let uv = |p: Vec3| sphere_uv(p);
        let close = |a: (f32, f32), b: (f32, f32)| {
            assert!((a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5, "{a:?} vs {b:?}")
        };

        close(uv(Vec3::Z), (0.5, 0.5)); // longitude 0, equator: image center
        close(uv(Vec3::X), (0.75, 0.5)); // 90 degrees east
        close(uv(Vec3::NEG_X), (0.25, 0.5)); // 90 degrees west
        close(uv(Vec3::Y), (0.5, 1.0)); // north pole: top of the image
        close(uv(Vec3::NEG_Y), (0.5, 0.0)); // south pole: bottom
        close(uv(Vec3::NEG_Z), (1.0, 0.5)); // opposite side: the image edge
    }

    #[test]
    fn sphere_uv_is_always_between_0_and_1() {
        // A spread of directions, including the poles and the seam.
        for i in 0..=40 {
            for j in 0..=40 {
                let theta = std::f32::consts::PI * i as f32 / 40.0;
                let alpha = std::f32::consts::TAU * j as f32 / 40.0;
                let p = Vec3::new(
                    theta.sin() * alpha.sin(),
                    theta.cos(),
                    theta.sin() * alpha.cos(),
                );
                let (u, v) = sphere_uv(p);

                assert!((0.0..=1.0).contains(&u), "u = {u}");
                assert!((0.0..=1.0).contains(&v), "v = {v}");
            }
        }
    }

    #[test]
    fn east_is_to_the_right_and_north_is_up_seen_from_plus_z() {
        let sphere = test_sphere();
        let at = |x: f32, y: f32| {
            let ray = Ray::new(Vec3::new(x, y, 5.0), Vec3::NEG_Z);
            sphere.hit(&ray, 0.0, f32::INFINITY).unwrap().uv.unwrap()
        };

        // Moving right on screen increases u (east); up increases v (north).
        assert!(at(0.6, 0.0).0 > at(0.0, 0.0).0);
        assert!(at(-0.6, 0.0).0 < at(0.0, 0.0).0);
        assert!(at(0.0, 0.6).1 > at(0.0, 0.0).1);
        assert!(at(0.0, -0.6).1 < at(0.0, 0.0).1);
    }

    #[test]
    fn uv_follows_the_sphere_when_it_is_rotated() {
        // Turning the sphere 90 degrees about Y brings object +Z (longitude 0)
        // around to world +X, so a ray from +X must see the image center.
        let sphere = Sphere::new(
            Transform::new(
                Vec3::ZERO,
                Vec3::new(0.0, std::f32::consts::FRAC_PI_2, 0.0),
                Vec3::ONE,
            ),
            Material::lambert(Vec3::ONE),
        );
        let ray = Ray::new(Vec3::new(5.0, 0.0, 0.0), Vec3::NEG_X);
        let (u, v) = sphere.hit(&ray, 0.0, f32::INFINITY).unwrap().uv.unwrap();

        assert!((u - 0.5).abs() < 1e-4 && (v - 0.5).abs() < 1e-4, "({u}, {v})");
    }

    #[test]
    fn uv_is_unaffected_by_radius_and_position() {
        let moved = Sphere::with_radius(3.0, Vec3::new(4.0, -2.0, 7.0), Material::lambert(Vec3::ONE));
        let ray = Ray::new(Vec3::new(4.0, -2.0, 20.0), Vec3::NEG_Z);
        let (u, v) = moved.hit(&ray, 0.0, f32::INFINITY).unwrap().uv.unwrap();

        assert!((u - 0.5).abs() < 1e-4 && (v - 0.5).abs() < 1e-4, "({u}, {v})");
    }
}
