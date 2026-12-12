//! The render loop: casts camera rays for every pixel, traces them through
//! the scene (with recursive metal reflection) and writes gamma-encoded
//! colors to the `Film`.
//!
//! # Metal reflection (final project)
//!
//! A hit on a reflective material returns
//!
//! ```text
//! L = shade_pixel(hit)  +  F(cos) * L(reflected ray)
//! ```
//!
//! where `F` is Schlick's Fresnel term (a color, `F0` for metals) and the
//! reflected ray is the mirror direction, randomly perturbed by the
//! material's roughness (glossy reflection). Rays bounce up to
//! `max_depth` times; a ray that runs out of bounces sees the sky.

use glam::Vec3;

use crate::camera::Camera;
use crate::film::Film;
use crate::material::shade_pixel;
use crate::ray::Ray;
use crate::reflection::{fresnel_schlick, glossy_direction, reflect};
use crate::rng::Rng;
use crate::scene::Scene;
use crate::shape::HitRecord;

/// Display gamma. Shading is computed in linear light and encoded for the
/// screen just before it is stored in the film.
const GAMMA: f32 = 2.2;

/// Smallest ray parameter accepted for camera rays.
const T_MIN: f32 = 1e-4;

/// How far reflected rays start above the surface (avoids hitting the
/// surface they just left, "self-intersection").
const REFLECTION_BIAS: f32 = 1e-3;

/// How the pixel samples are placed.
#[derive(Clone, Copy, Debug)]
pub enum Sampling {
    /// `n x n` evenly spaced sub-pixels (1 = the pixel center).
    Grid(u32),
    /// `n` randomly jittered samples (1 = the pixel center). Needed for
    /// distributed ray tracing, where each sample also draws random
    /// reflection directions.
    Jittered(u32),
}

/// How reflective materials are treated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReflectionMode {
    /// The "before" renderer: metals are perfect white mirrors (no Fresnel,
    /// no roughness, no highlights); other materials do not reflect.
    Mirror,
    /// The full model: Schlick Fresnel with colored `F0` plus glossy
    /// reflection for every material with a reflectance.
    Fresnel,
}

/// Settings for one render.
#[derive(Clone, Copy, Debug)]
pub struct RenderOptions {
    pub sampling: Sampling,
    /// Maximum number of reflection bounces after the camera ray.
    pub max_depth: u32,
    pub reflection: ReflectionMode,
    /// Threads to use (0 = all available).
    pub threads: usize,
    /// Smallest accepted hit distance for every ray (the "epsilon").
    pub t_min: f32,
    /// How far reflected rays start above the surface. Zero (with
    /// `t_min = 0`) reproduces the self-intersection "acne" bug.
    pub reflection_bias: f32,
    /// Added to every pixel sample's random seed, so a measurement render
    /// can use different random numbers than its reference.
    pub seed: u32,
}

impl RenderOptions {
    pub fn new(sampling: Sampling, reflection: ReflectionMode) -> Self {
        Self {
            sampling,
            max_depth: 5,
            reflection,
            threads: 0,
            t_min: T_MIN,
            reflection_bias: REFLECTION_BIAS,
            seed: 0,
        }
    }
}

/// Renders a scene as seen by a camera (Stage 2-4 entry point).
///
/// Each pixel is divided into `samples_per_axis x samples_per_axis` evenly
/// spaced sub-pixels (1 = a single ray through the pixel center). Every
/// sample is clamped to `0..=1`; the average is then gamma-encoded and
/// written to the film.
pub fn render_scene(
    camera: &Camera,
    scene: &Scene,
    width: u32,
    height: u32,
    samples_per_axis: u32,
) -> Film {
    assert!(samples_per_axis >= 1, "At least one sample per pixel");

    render_with(
        camera,
        scene,
        width,
        height,
        &RenderOptions::new(Sampling::Grid(samples_per_axis), ReflectionMode::Fresnel),
    )
}

/// Renders with explicit options (sampling pattern, bounce limit, metal
/// model, thread count).
pub fn render_with(
    camera: &Camera,
    scene: &Scene,
    width: u32,
    height: u32,
    options: &RenderOptions,
) -> Film {
    let threads = if options.threads == 0 {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    } else {
        options.threads
    }
    .min(height as usize)
    .max(1);

    // Thread k renders rows k, k + threads, k + 2*threads, ... so that
    // expensive and cheap parts of the image are spread evenly.
    let rows: Vec<(u32, Vec<Vec3>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|k| {
                scope.spawn(move || {
                    (k as u32..height)
                        .step_by(threads)
                        .map(|y| (y, render_row(camera, scene, y, width, height, options)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();

        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("render thread panicked"))
            .collect()
    });

    let mut film = Film::new(width, height);

    for (y, colors) in rows {
        for (x, color) in colors.into_iter().enumerate() {
            film.set_pixel(x as u32, y, color);
        }
    }

    film
}

/// Renders one row of pixels and returns their gamma-encoded colors.
fn render_row(
    camera: &Camera,
    scene: &Scene,
    y: u32,
    width: u32,
    height: u32,
    options: &RenderOptions,
) -> Vec<Vec3> {
    let count = match options.sampling {
        Sampling::Grid(n) => n * n,
        Sampling::Jittered(n) => n,
    };

    (0..width)
        .map(|x| {
            let mut sum = Vec3::ZERO;

            for i in 0..count {
                let mut rng = Rng::for_sample(x, y, i.wrapping_add(options.seed));

                // Position inside the pixel, in 0..1 on both axes.
                let (jx, jy) = match options.sampling {
                    Sampling::Grid(n) => (
                        ((i % n) as f32 + 0.5) / n as f32,
                        ((i / n) as f32 + 0.5) / n as f32,
                    ),
                    Sampling::Jittered(1) => (0.5, 0.5),
                    Sampling::Jittered(_) => (rng.next_f32(), rng.next_f32()),
                };

                let s = (x as f32 + jx) / width as f32;
                let t = (y as f32 + jy) / height as f32;
                let color = trace(scene, &camera.ray(s, t), 0, options, &mut rng);

                // Clamping each sample also tames fireflies.
                sum += color.clamp(Vec3::ZERO, Vec3::ONE);
            }

            (sum / count as f32).powf(1.0 / GAMMA)
        })
        .collect()
}

/// Returns the linear (not gamma-encoded) color seen along a ray: the shaded
/// color of the closest hit plus, for reflective materials, the Fresnel
/// weighted color of the reflected ray; or the sky if the ray hits nothing.
fn trace(scene: &Scene, ray: &Ray, depth: u32, options: &RenderOptions, rng: &mut Rng) -> Vec3 {
    let Some(hit) = scene.closest_hit(ray, options.t_min, f32::INFINITY) else {
        return scene.background(ray);
    };

    let material = hit.material;
    let point = hit.point;

    if material.reflectance == Vec3::ZERO {
        return shade_pixel(ray, &hit, scene);
    }

    // In Mirror mode only metals reflect, and they do so perfectly.
    let mirror_mode = options.reflection == ReflectionMode::Mirror;

    if mirror_mode && !material.is_metal() {
        return shade_pixel(ray, &hit, scene);
    }

    // Face the normal toward the ray so that thin or back-facing hits
    // behave.
    let view = -ray.direction().normalize();
    let normal = if hit.normal.dot(view) < 0.0 {
        -hit.normal
    } else {
        hit.normal
    };

    let (fresnel, roughness, local) = if mirror_mode {
        (Vec3::ONE, 0.0, Vec3::ZERO)
    } else {
        let fresnel = fresnel_schlick(material.reflectance, normal.dot(view));
        let hit = HitRecord { normal, ..hit };

        (fresnel, material.roughness, shade_pixel(ray, &hit, scene))
    };

    let mirror = reflect(-view, normal);
    let direction = glossy_direction(mirror, normal, roughness, rng);
    let origin = point + normal * options.reflection_bias;
    let reflected_ray = Ray::new(origin, direction);

    let reflected = if depth >= options.max_depth {
        scene.background(&reflected_ray)
    } else {
        trace(scene, &reflected_ray, depth + 1, options, rng)
    };

    local + fresnel * reflected
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::PointLight;
    use crate::material::Material;
    use crate::sphere::Sphere;

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < 0.001,
            "Expected {expected}, but got {actual}"
        );
    }

    fn encode(linear: Vec3) -> Vec3 {
        linear.powf(1.0 / GAMMA)
    }

    fn test_camera() -> Camera {
        Camera::new(
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, -1.0),
            1.0,
            std::f32::consts::FRAC_PI_2,
        )
    }

    #[test]
    fn render_uses_material_color_when_ray_hits() {
        let mut scene = Scene::new();
        scene.set_ambient(Vec3::ONE);
        scene.add_shape(Sphere::with_radius(
            1.0,
            Vec3::new(0.0, 0.0, -3.0),
            Material::lambert(Vec3::new(1.0, 0.25, 0.0)),
        ));

        let film = render_scene(&test_camera(), &scene, 1, 1, 1);

        assert_vec3_approx(film.get_pixel(0, 0), encode(Vec3::new(1.0, 0.25, 0.0)));
    }

    #[test]
    fn render_uses_background_when_ray_misses() {
        let mut scene = Scene::new();
        let sky = Vec3::new(0.1, 0.2, 0.3);
        scene.set_sky(sky, sky);
        scene.add_shape(Sphere::with_radius(
            1.0,
            Vec3::new(5.0, 0.0, -3.0),
            Material::lambert(Vec3::ONE),
        ));

        let film = render_scene(&test_camera(), &scene, 1, 1, 1);

        assert_vec3_approx(film.get_pixel(0, 0), encode(sky));
    }

    #[test]
    fn render_chooses_the_closest_overlapping_sphere() {
        let mut scene = Scene::new();
        scene.set_ambient(Vec3::ONE);
        scene.add_shape(Sphere::with_radius(
            1.0,
            Vec3::new(0.0, 0.0, -5.0),
            Material::lambert(Vec3::new(1.0, 0.0, 0.0)),
        ));
        scene.add_shape(Sphere::with_radius(
            1.0,
            Vec3::new(0.0, 0.0, -3.0),
            Material::lambert(Vec3::new(0.0, 1.0, 0.0)),
        ));

        let film = render_scene(&test_camera(), &scene, 1, 1, 1);

        assert_vec3_approx(film.get_pixel(0, 0), Vec3::new(0.0, 1.0, 0.0));
    }

    #[test]
    fn lit_pixel_is_brighter_than_shadowed_pixel() {
        let mut scene = Scene::new();
        scene.add_light(PointLight::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ONE));
        scene.add_shape(Sphere::with_radius(
            1.0,
            Vec3::new(0.0, 0.0, -3.0),
            Material::lambert(Vec3::ONE),
        ));

        let lit = render_scene(&test_camera(), &scene, 1, 1, 1).get_pixel(0, 0);

        scene.add_shape(Sphere::with_radius(
            0.5,
            Vec3::new(0.0, 0.0, 2.0),
            Material::lambert(Vec3::ONE),
        ));
        // The blocker sits between the light and the sphere but behind the
        // camera, so the pixel is unchanged except for the shadow.
        let shadowed = render_scene(&test_camera(), &scene, 1, 1, 1).get_pixel(0, 0);

        assert!(lit.x > 0.5);
        assert!(shadowed.x < 0.01);
    }

    fn mirror_sphere_scene(material: Material) -> Scene {
        let mut scene = Scene::new();
        scene.set_sky(Vec3::new(0.2, 0.4, 0.6), Vec3::new(0.2, 0.4, 0.6));
        scene.add_shape(Sphere::with_radius(1.0, Vec3::new(0.0, 0.0, -3.0), material));
        scene
    }

    fn one_pixel(scene: &Scene, mode: ReflectionMode) -> Vec3 {
        let options = RenderOptions::new(Sampling::Grid(1), mode);
        render_with(&test_camera(), scene, 1, 1, &options).get_pixel(0, 0)
    }

    #[test]
    fn mirror_head_on_shows_the_sky_times_f0() {
        // Looking straight at the sphere, the reflection returns along the
        // ray and sees the sky: color = F0 * sky.
        let f0 = Vec3::new(1.0, 0.5, 0.25);
        let scene = mirror_sphere_scene(Material::metal(f0, 0.0));
        let sky = Vec3::new(0.2, 0.4, 0.6);

        assert_vec3_approx(
            one_pixel(&scene, ReflectionMode::Fresnel),
            encode(f0 * sky),
        );
    }

    #[test]
    fn mirror_mode_ignores_f0_and_reflects_fully() {
        let scene = mirror_sphere_scene(Material::metal(Vec3::new(1.0, 0.5, 0.25), 0.0));

        assert_vec3_approx(
            one_pixel(&scene, ReflectionMode::Mirror),
            encode(Vec3::new(0.2, 0.4, 0.6)),
        );
    }

    #[test]
    fn two_mirrors_facing_each_other_stop_at_the_bounce_limit() {
        let mut scene = Scene::new();
        scene.set_sky(Vec3::ONE, Vec3::ONE);
        let mirror = Material::metal(Vec3::ONE, 0.0);
        scene.add_shape(Sphere::with_radius(1.0, Vec3::new(0.0, 0.0, -3.0), mirror.clone()));
        scene.add_shape(Sphere::with_radius(1.0, Vec3::new(0.0, 0.0, 3.0), mirror));

        // Must terminate (the camera sits between the two spheres).
        let color = one_pixel(&scene, ReflectionMode::Fresnel);

        assert!(color.x.is_finite());
    }

    #[test]
    fn glossy_render_is_repeatable_and_thread_independent() {
        let scene = mirror_sphere_scene(Material::metal(Vec3::splat(0.9), 0.4));
        let mut options = RenderOptions::new(Sampling::Jittered(8), ReflectionMode::Fresnel);

        options.threads = 1;
        let a = render_with(&test_camera(), &scene, 4, 4, &options);
        options.threads = 3;
        let b = render_with(&test_camera(), &scene, 4, 4, &options);

        for y in 0..4 {
            for x in 0..4 {
                assert_eq!(a.get_pixel(x, y), b.get_pixel(x, y));
            }
        }
    }
}
