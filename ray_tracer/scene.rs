//! `Scene`: the shapes, lights, ambient light and sky that make up a world,
//! plus the queries the renderer and shader need (closest hit, shadow test).

use glam::Vec3;

use crate::light::PointLight;
use crate::ray::Ray;
use crate::shape::{HitRecord, Shape};

/// A collection of shapes and lights, plus the ambient light and sky.
pub struct Scene {
    shapes: Vec<Box<dyn Shape>>,
    lights: Vec<PointLight>,
    ambient: Vec3,
    sky_horizon: Vec3,
    sky_zenith: Vec3,
}

impl Scene {
    /// Creates an empty scene with no ambient light and a black sky.
    pub fn new() -> Self {
        Self {
            shapes: Vec::new(),
            lights: Vec::new(),
            ambient: Vec3::ZERO,
            sky_horizon: Vec3::ZERO,
            sky_zenith: Vec3::ZERO,
        }
    }

    pub fn add_shape(&mut self, shape: impl Shape + 'static) {
        self.shapes.push(Box::new(shape));
    }

    pub fn add_light(&mut self, light: PointLight) {
        self.lights.push(light);
    }

    /// Sets the ambient light color. It is multiplied by each material's
    /// diffuse color.
    pub fn set_ambient(&mut self, ambient: Vec3) {
        self.ambient = ambient;
    }

    /// Sets the background gradient: `horizon` at eye level blending to
    /// `zenith` straight up.
    pub fn set_sky(&mut self, horizon: Vec3, zenith: Vec3) {
        self.sky_horizon = horizon;
        self.sky_zenith = zenith;
    }

    /// How many shapes the scene holds.
    pub fn shape_count(&self) -> usize {
        self.shapes.len()
    }

    pub fn lights(&self) -> &[PointLight] {
        &self.lights
    }

    pub fn ambient(&self) -> Vec3 {
        self.ambient
    }

    /// The color seen along a ray that hits nothing.
    pub fn background(&self, ray: &Ray) -> Vec3 {
        let blend = ray.direction().normalize().y.clamp(0.0, 1.0);
        self.sky_horizon + (self.sky_zenith - self.sky_horizon) * blend
    }

    /// Tests every shape and returns the closest hit in `t_min..=t_max`.
    pub fn closest_hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord<'_>> {
        let mut closest: Option<HitRecord<'_>> = None;
        let mut closest_t = t_max;

        for shape in &self.shapes {
            // Shrinking t_max lets later shapes reject farther hits early.
            if let Some(hit) = shape.hit(ray, t_min, closest_t) {
                closest_t = hit.t;
                closest = Some(hit);
            }
        }

        closest
    }

    /// Returns true if anything blocks the ray between `t_min` and `t_max`.
    /// Used for shadow rays, where any hit is enough.
    pub fn is_occluded(&self, ray: &Ray, t_min: f32, t_max: f32) -> bool {
        self.shapes
            .iter()
            .any(|shape| shape.hit(ray, t_min, t_max).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material::Material;
    use crate::plane::Plane;
    use crate::sphere::Sphere;

    fn matte(r: f32, g: f32, b: f32) -> Material {
        Material::lambert(Vec3::new(r, g, b))
    }

    #[test]
    fn closest_hit_picks_nearest_shape_of_mixed_types() {
        let mut scene = Scene::new();
        scene.add_shape(Plane::horizontal(-1.0, matte(0.0, 0.0, 1.0)));
        scene.add_shape(Sphere::with_radius(
            1.0,
            Vec3::new(0.0, 0.0, -5.0),
            matte(1.0, 0.0, 0.0),
        ));

        // Straight ahead: sphere (t = 4) beats nothing.
        let ahead = Ray::new(Vec3::ZERO, Vec3::NEG_Z);
        let hit = scene.closest_hit(&ahead, 0.0, f32::INFINITY).unwrap();
        assert_eq!(hit.material.diffuse, Vec3::new(1.0, 0.0, 0.0));
        assert!((hit.t - 4.0).abs() < 0.00001);

        // Downward: only the plane.
        let down = Ray::new(Vec3::ZERO, Vec3::NEG_Y);
        let hit = scene.closest_hit(&down, 0.0, f32::INFINITY).unwrap();
        assert_eq!(hit.material.diffuse, Vec3::new(0.0, 0.0, 1.0));
    }

    #[test]
    fn closest_hit_is_independent_of_insertion_order() {
        let near = Sphere::with_radius(1.0, Vec3::new(0.0, 0.0, -3.0), matte(0.0, 1.0, 0.0));
        let far = Sphere::with_radius(1.0, Vec3::new(0.0, 0.0, -5.0), matte(1.0, 0.0, 0.0));
        let mut scene = Scene::new();
        scene.add_shape(near);
        scene.add_shape(far);

        let ray = Ray::new(Vec3::ZERO, Vec3::NEG_Z);
        let hit = scene.closest_hit(&ray, 0.0, f32::INFINITY).unwrap();

        assert_eq!(hit.material.diffuse, Vec3::new(0.0, 1.0, 0.0));
    }

    #[test]
    fn occlusion_respects_distance_limit() {
        let mut scene = Scene::new();
        scene.add_shape(Sphere::with_radius(
            1.0,
            Vec3::new(0.0, 0.0, -5.0),
            matte(1.0, 1.0, 1.0),
        ));
        let ray = Ray::new(Vec3::ZERO, Vec3::NEG_Z);

        assert!(scene.is_occluded(&ray, 0.0, 10.0));
        // Light sits in front of the sphere: nothing blocks it.
        assert!(!scene.is_occluded(&ray, 0.0, 2.0));
    }

    #[test]
    fn background_blends_horizon_to_zenith() {
        let mut scene = Scene::new();
        scene.set_sky(Vec3::ZERO, Vec3::ONE);

        assert_eq!(scene.background(&Ray::new(Vec3::ZERO, Vec3::X)), Vec3::ZERO);
        assert_eq!(scene.background(&Ray::new(Vec3::ZERO, Vec3::Y)), Vec3::ONE);
    }
}
