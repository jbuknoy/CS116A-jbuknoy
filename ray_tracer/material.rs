//! `Material` and the Blinn-Phong shader `shade_pixel`.
//!
//! Blinn-Phong covers Lambert as a special case: set the specular color to
//! black and only the diffuse `n.l` term remains. Shadows are hard shadows:
//! each light is skipped if a shadow ray toward it hits any shape first.
//!
//! A material can also carry a `Texture`. When the hit reports `(u, v)`
//! coordinates, the color looked up in the picture replaces the plain diffuse
//! color in the shader (tinted by `diffuse`, so keep it white to show the
//! picture's own colors). The specular highlight is unchanged.

use std::sync::Arc;

use glam::Vec3;

use crate::ray::Ray;
use crate::scene::Scene;
use crate::shape::HitRecord;
use crate::texture::Texture;

/// How far shadow rays start above the surface, to avoid self-shadowing
/// ("shadow acne") caused by floating-point error.
const SHADOW_BIAS: f32 = 1e-3;

/// Surface appearance for Blinn-Phong shading.
///
/// A purely diffuse (Lambert) surface is a Blinn-Phong material whose
/// specular color is black.
#[derive(Clone, Debug)]
pub struct Material {
    /// Diffuse (base) color, `k_d`. With a texture it is a tint that is
    /// multiplied with the picture's color (white leaves the picture as is).
    pub diffuse: Vec3,
    /// Specular highlight color, `k_s`.
    pub specular: Vec3,
    /// Phong power `p`: larger values give smaller, sharper highlights.
    pub shininess: f32,
    /// Light the surface gives off by itself, added to the shaded color
    /// whether or not any light reaches it. Zero for ordinary surfaces.
    pub emission: Vec3,
    /// Optional picture that replaces the diffuse color point by point.
    /// Shared (`Arc`) so many shapes can use one loaded image.
    pub texture: Option<Arc<Texture>>,
    /// Reflectance at normal incidence, `F0` in Schlick's Fresnel
    /// approximation, as a color. Black (the default) means the surface does
    /// not reflect its surroundings at all.
    pub reflectance: Vec3,
    /// Glossy blur of the reflection: 0 is a perfect mirror, larger values
    /// scatter the reflection ray more (worn metal).
    pub roughness: f32,
}

impl Material {
    pub fn new(diffuse: Vec3, specular: Vec3, shininess: f32) -> Self {
        assert!(shininess > 0.0, "Shininess must be positive");

        Self {
            diffuse,
            specular,
            shininess,
            emission: Vec3::ZERO,
            texture: None,
            reflectance: Vec3::ZERO,
            roughness: 0.0,
        }
    }

    /// A polished or worn metal: no diffuse term, a colored base
    /// reflectance `f0` (Schlick Fresnel) and a `roughness` that blurs the
    /// reflection. Lights still leave a highlight whose tightness follows the
    /// roughness.
    pub fn metal(f0: Vec3, roughness: f32) -> Self {
        assert!(roughness >= 0.0, "Roughness cannot be negative");

        // Blinn-Phong power that matches the glossy lobe's width.
        let shininess = (2.0 / (roughness * roughness + 1e-4) - 2.0).clamp(6.0, 4000.0);

        Self {
            reflectance: f0,
            roughness,
            ..Self::new(Vec3::ZERO, f0, shininess)
        }
    }

    /// Adds a Fresnel reflection (for example a faint clear-coat on a floor)
    /// to an ordinary material.
    pub fn with_reflection(mut self, f0: Vec3, roughness: f32) -> Self {
        self.reflectance = f0;
        self.roughness = roughness;
        self
    }

    /// True for metals: reflective with no diffuse color.
    pub fn is_metal(&self) -> bool {
        self.diffuse == Vec3::ZERO && self.reflectance != Vec3::ZERO
    }

    /// A matte material with no specular highlight (pure Lambert shading).
    pub fn lambert(diffuse: Vec3) -> Self {
        Self::new(diffuse, Vec3::ZERO, 1.0)
    }

    /// A surface that glows with `color` and ignores lights (for stars).
    pub fn emissive(color: Vec3) -> Self {
        Self {
            emission: color,
            ..Self::new(Vec3::ZERO, Vec3::ZERO, 1.0)
        }
    }

    /// A textured material: the picture supplies the diffuse color and the
    /// specular highlight is `specular` / `shininess`. The tint is white so
    /// the picture's colors show as they are.
    pub fn textured(texture: Arc<Texture>, specular: Vec3, shininess: f32) -> Self {
        Self {
            texture: Some(texture),
            ..Self::new(Vec3::ONE, specular, shininess)
        }
    }

    /// The diffuse color at a surface point: the texture color at `uv`
    /// (times the `diffuse` tint) if there is both a texture and a `uv`,
    /// otherwise just `diffuse`.
    pub fn diffuse_at(&self, uv: Option<(f32, f32)>) -> Vec3 {
        match (&self.texture, uv) {
            (Some(texture), Some((u, v))) => self.diffuse * texture.sample(u, v),
            _ => self.diffuse,
        }
    }
}

/// Computes the color seen along `ray` at the intersection `hit` using
/// Blinn-Phong shading with hard shadows from point lights:
///
/// ```text
/// L = emission
///   + k_d * I_ambient
///   + sum over unshadowed lights of
///       I * ( k_d * max(0, n.l) + k_s * max(0, n.h)^p )
/// ```
///
/// where `l` points to the light, `v` points back to the viewer, and
/// `h = normalize(l + v)` is the half vector. `k_d` is the material's
/// diffuse color, or the texture color at the hit's `(u, v)` when the
/// material has a texture. The result is not clamped.
pub fn shade_pixel(ray: &Ray, hit: &HitRecord, scene: &Scene) -> Vec3 {
    let material = hit.material;
    let normal = hit.normal;
    let view = -ray.direction().normalize();

    // The diffuse color comes from the texture when there is one: this is
    // where the picture is "wrapped" onto the surface.
    let diffuse_color = material.diffuse_at(hit.uv);

    let mut color = material.emission + diffuse_color * scene.ambient();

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

        let diffuse = diffuse_color * n_dot_l;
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

    // ----- textures and emission -----

    use crate::texture::Texture;

    fn unit_sphere(material: Material) -> Sphere {
        Sphere::with_radius(1.0, Vec3::ZERO, material)
    }

    /// Shades the sphere at the point where a ray from +Z at `(x, y)` lands,
    /// with only ambient light (so the result is exactly the diffuse color).
    fn shade_ambient(material: Material, x: f32, y: f32) -> Vec3 {
        let mut scene = Scene::new();
        scene.set_ambient(Vec3::ONE);
        scene.add_shape(unit_sphere(material));

        let ray = Ray::new(Vec3::new(x, y, 5.0), Vec3::NEG_Z);
        let hit = scene.closest_hit(&ray, 0.0, f32::INFINITY).unwrap();

        shade_pixel(&ray, &hit, &scene)
    }

    #[test]
    fn a_texture_replaces_the_diffuse_color() {
        let texture = Arc::new(Texture::from_pixels(1, 1, vec![Vec3::new(0.2, 0.4, 0.6)]));
        let material = Material::textured(texture, Vec3::ZERO, 1.0);

        assert_vec3_approx(shade_ambient(material, 0.1, 0.1), Vec3::new(0.2, 0.4, 0.6));
    }

    #[test]
    fn the_diffuse_color_tints_the_texture() {
        let texture = Arc::new(Texture::from_pixels(1, 1, vec![Vec3::new(0.2, 0.4, 0.6)]));
        let mut material = Material::textured(texture, Vec3::ZERO, 1.0);
        material.diffuse = Vec3::new(0.5, 1.0, 1.0);

        assert_vec3_approx(shade_ambient(material, 0.1, 0.1), Vec3::new(0.1, 0.4, 0.6));
    }

    #[test]
    fn a_hit_without_uv_falls_back_to_the_plain_diffuse_color() {
        let texture = Arc::new(Texture::from_pixels(1, 1, vec![Vec3::new(0.9, 0.0, 0.0)]));
        let mut material = Material::textured(texture, Vec3::ZERO, 1.0);
        material.diffuse = Vec3::new(0.3, 0.3, 0.3);

        // A plane reports no (u, v).
        assert_vec3_approx(material.diffuse_at(None), Vec3::splat(0.3));
        let mut scene = Scene::new();
        scene.set_ambient(Vec3::ONE);
        scene.add_shape(Plane::horizontal(0.0, material));
        let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), Vec3::NEG_Y);
        let hit = scene.closest_hit(&ray, 0.0, f32::INFINITY).unwrap();

        assert_vec3_approx(shade_pixel(&ray, &hit, &scene), Vec3::splat(0.3));
    }

    #[test]
    fn north_is_up_on_a_textured_sphere() {
        // Top row red, bottom row blue.
        let texture = Arc::new(Texture::from_pixels(
            1,
            2,
            vec![Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)],
        ));
        let material = Material::textured(texture, Vec3::ZERO, 1.0);

        assert_vec3_approx(shade_ambient(material.clone(), 0.0, 0.8), Vec3::new(1.0, 0.0, 0.0));
        assert_vec3_approx(shade_ambient(material, 0.0, -0.8), Vec3::new(0.0, 0.0, 1.0));
    }

    #[test]
    fn east_is_right_on_a_textured_sphere() {
        // Left half red, right half green, seen from +Z.
        let texture = Arc::new(Texture::from_pixels(
            2,
            1,
            vec![Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)],
        ));
        let material = Material::textured(texture, Vec3::ZERO, 1.0);

        let right = shade_ambient(material.clone(), 0.8, 0.0);
        let left = shade_ambient(material, -0.8, 0.0);

        assert!(right.y > right.x, "right side should be green: {right}");
        assert!(left.x > left.y, "left side should be red: {left}");
    }

    #[test]
    fn specular_highlight_is_not_changed_by_the_texture() {
        // Black texture: only the specular term can contribute light.
        let texture = Arc::new(Texture::from_pixels(1, 1, vec![Vec3::ZERO]));
        let mut scene = Scene::new();
        scene.add_light(PointLight::new(Vec3::new(0.0, 0.0, 10.0), Vec3::ONE));
        scene.add_shape(unit_sphere(Material::textured(texture, Vec3::ONE, 20.0)));

        let ray = Ray::new(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z);
        let hit = scene.closest_hit(&ray, 0.0, f32::INFINITY).unwrap();

        // Light and viewer both straight ahead: n.h = 1, full highlight.
        assert!(shade_pixel(&ray, &hit, &scene).x > 0.95);
    }

    #[test]
    fn emissive_material_glows_without_any_light() {
        let color = shade_ambient(Material::emissive(Vec3::new(1.0, 0.9, 0.7)), 0.0, 0.0);

        assert_vec3_approx(color, Vec3::new(1.0, 0.9, 0.7));
    }
}
