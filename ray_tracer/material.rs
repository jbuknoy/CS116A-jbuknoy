//! `Material` and the Blinn-Phong shader `shade_pixel`.
//!
//! Blinn-Phong covers Lambert as a special case: set the specular color to
//! black and only the diffuse `n.l` term remains. Shadows are hard shadows:
//! each light is skipped if a shadow ray toward it hits any shape first.

use glam::Vec3;

use crate::ray::Ray;
use crate::scene::Scene;
use crate::shape::HitRecord;

/// How far shadow rays start above the surface, to avoid self-shadowing
/// ("shadow acne") caused by floating-point error.
const SHADOW_BIAS: f32 = 1e-3;

/// Surface appearance for Blinn-Phong shading.
///
/// A purely diffuse (Lambert) surface is a Blinn-Phong material whose
/// specular color is black.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    /// Diffuse (base) color, `k_d`.
    pub diffuse: Vec3,
    /// Specular highlight color, `k_s`.
    pub specular: Vec3,
    /// Phong power `p`: larger values give smaller, sharper highlights.
    pub shininess: f32,
}

impl Material {
    pub fn new(diffuse: Vec3, specular: Vec3, shininess: f32) -> Self {
        assert!(shininess > 0.0, "Shininess must be positive");

        Self {
            diffuse,
            specular,
            shininess,
        }
    }

    /// A matte material with no specular highlight (pure Lambert shading).
    pub fn lambert(diffuse: Vec3) -> Self {
        Self::new(diffuse, Vec3::ZERO, 1.0)
    }
}

/// Computes the color seen along `ray` at the intersection `hit` using
/// Blinn-Phong shading with hard shadows from point lights:
///
/// ```text
/// L = k_d * I_ambient
///   + sum over unshadowed lights of
///       I * ( k_d * max(0, n.l) + k_s * max(0, n.h)^p )
/// ```
///
/// where `l` points to the light, `v` points back to the viewer, and
/// `h = normalize(l + v)` is the half vector. The result is not clamped.
pub fn shade_pixel(ray: &Ray, hit: &HitRecord, scene: &Scene) -> Vec3 {
    let material = hit.material;
    let normal = hit.normal;
    let view = -ray.direction().normalize();

    let mut color = material.diffuse * scene.ambient();

    // Start shadow rays slightly off the surface.
    let shadow_origin = hit.point + normal * SHADOW_BIAS;

    for light in scene.lights() {
        let to_light = light.position - shadow_origin;
        let distance = to_light.length();
        let light_dir = to_light / distance;

        let n_dot_l = normal.dot(light_dir);

        // The light is behind the surface: no diffuse or specular light.
        if n_dot_l <= 0.0 {
            continue;
        }

        // Hard shadow: anything between the surface and the light blocks it.
        let shadow_ray = Ray::new(shadow_origin, light_dir);

        if scene.is_occluded(&shadow_ray, 0.0, distance) {
            continue;
        }

        let half = (light_dir + view).normalize();
        let n_dot_h = normal.dot(half).max(0.0);

        let diffuse = material.diffuse * n_dot_l;
        let specular = material.specular * n_dot_h.powf(material.shininess);

        color += light.intensity * (diffuse + specular);
    }

    color
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::PointLight;
    use crate::plane::Plane;
    use crate::shape::Shape;
    use crate::sphere::Sphere;

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < 0.0001,
            "Expected {expected}, but got {actual}"
        );
    }

    /// Ground plane at y = 0 viewed by a ray hitting the origin from above.
    fn shade_ground(material: Material, scene: &mut Scene, ray: Ray) -> Vec3 {
        scene.add_shape(Plane::horizontal(0.0, material));
        let hit = scene.closest_hit(&ray, 0.0, f32::INFINITY).unwrap();

        shade_pixel(&ray, &hit, scene)
    }

    #[test]
    fn ambient_only_is_diffuse_times_ambient() {
        let mut scene = Scene::new();
        scene.set_ambient(Vec3::splat(0.5));

        let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), Vec3::NEG_Y);
        let color = shade_ground(Material::lambert(Vec3::new(1.0, 0.5, 0.0)), &mut scene, ray);

        assert_vec3_approx(color, Vec3::new(0.5, 0.25, 0.0));
    }

    #[test]
    fn lambert_follows_cosine_law() {
        let mut scene = Scene::new();
        // Light 45 degrees off the normal: n.l = cos(45) = 0.7071.
        scene.add_light(PointLight::new(Vec3::new(10.0, 10.0, 0.0), Vec3::ONE));

        let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), Vec3::NEG_Y);
        let color = shade_ground(Material::lambert(Vec3::splat(0.8)), &mut scene, ray);

        assert_vec3_approx(color, Vec3::splat(0.8 * std::f32::consts::FRAC_1_SQRT_2));
    }

    #[test]
    fn light_behind_surface_contributes_nothing() {
        let mut scene = Scene::new();
        scene.add_light(PointLight::new(Vec3::new(0.0, -5.0, 0.0), Vec3::ONE));

        let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), Vec3::NEG_Y);
        let color = shade_ground(Material::lambert(Vec3::ONE), &mut scene, ray);

        assert_vec3_approx(color, Vec3::ZERO);
    }

    #[test]
    fn highlight_peaks_when_half_vector_matches_normal() {
        // Viewer and light mirror each other about the normal, so n.h = 1.
        let mut scene = Scene::new();
        scene.add_light(PointLight::new(Vec3::new(-5.0, 5.0, 0.0), Vec3::ONE));

        let material = Material::new(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0), 50.0);
        let eye = Vec3::new(5.0, 5.0, 0.0);
        let ray = Ray::new(eye, (Vec3::ZERO - eye).normalize());
        let color = shade_ground(material, &mut scene, ray);

        // Shadow origin sits 1e-3 above the plane, so allow a small error.
        assert!(color.x > 0.99, "peak highlight should be ~1, got {color}");
    }

    #[test]
    fn higher_shininess_narrows_the_highlight() {
        // Same off-peak geometry: the larger power must be dimmer.
        let shade_with = |power: f32| {
            let mut scene = Scene::new();
            scene.add_light(PointLight::new(Vec3::new(-5.0, 5.0, 0.0), Vec3::ONE));
            let material = Material::new(Vec3::ZERO, Vec3::ONE, power);
            let eye = Vec3::new(8.0, 3.0, 0.0);
            let ray = Ray::new(eye, (Vec3::ZERO - eye).normalize());
            shade_ground(material, &mut scene, ray).x
        };

        assert!(shade_with(10.0) > shade_with(200.0));
    }

    #[test]
    fn sphere_casts_a_hard_shadow_on_the_ground() {
        let mut scene = Scene::new();
        scene.add_light(PointLight::new(Vec3::new(0.0, 10.0, 0.0), Vec3::ONE));
        scene.add_shape(Sphere::with_radius(
            1.0,
            Vec3::new(0.0, 3.0, 0.0),
            Material::lambert(Vec3::ONE),
        ));
        scene.add_shape(Plane::horizontal(0.0, Material::lambert(Vec3::ONE)));

        // Directly under the sphere: shadowed. Far to the side: lit.
        let shaded_at = |x: f32| {
            let ray = Ray::new(Vec3::new(x, 1.0, 0.0), Vec3::NEG_Y);
            let hit = scene.closest_hit(&ray, 0.0, f32::INFINITY).unwrap();
            assert!(hit.material.diffuse == Vec3::ONE);
            shade_pixel(&ray, &hit, &scene)
        };

        assert_vec3_approx(shaded_at(0.0), Vec3::ZERO);
        assert!(shaded_at(6.0).x > 0.3);
    }

    #[test]
    fn shape_trait_object_exposes_material() {
        let sphere: Box<dyn Shape> = Box::new(Sphere::with_radius(
            1.0,
            Vec3::ZERO,
            Material::new(Vec3::X, Vec3::Y, 8.0),
        ));

        assert_eq!(sphere.material().shininess, 8.0);
    }
}
