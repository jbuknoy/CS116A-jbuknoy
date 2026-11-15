//! The render loop: casts camera rays for every pixel, shades the closest
//! hit and writes gamma-encoded colors to the `Film`.

use glam::Vec3;

use crate::camera::Camera;
use crate::film::Film;
use crate::material::shade_pixel;
use crate::ray::Ray;
use crate::scene::Scene;

/// Display gamma. Shading is computed in linear light and encoded for the
/// screen just before it is stored in the film.
const GAMMA: f32 = 2.2;

/// Smallest ray parameter accepted for camera rays.
const T_MIN: f32 = 1e-4;

/// Renders a scene as seen by a camera.
///
/// Each pixel is divided into `samples_per_axis x samples_per_axis` evenly
/// spaced sub-pixels (1 = a single ray through the pixel center). Every
/// sample is shaded with Blinn-Phong and clamped to `0..=1`; the average is
/// then gamma-encoded and written to the film. Averaging several samples
/// smooths jagged edges.
pub fn render_scene(
    camera: &Camera,
    scene: &Scene,
    width: u32,
    height: u32,
    samples_per_axis: u32,
) -> Film {
    assert!(samples_per_axis >= 1, "At least one sample per pixel");

    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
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
                        .map(|y| {
                            (
                                y,
                                render_row(camera, scene, y, width, height, samples_per_axis),
                            )
                        })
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
    samples_per_axis: u32,
) -> Vec<Vec3> {
    let samples = samples_per_axis as f32;
    let sample_count = (samples_per_axis * samples_per_axis) as f32;

    (0..width)
        .map(|x| {
            let mut sum = Vec3::ZERO;

            for sy in 0..samples_per_axis {
                for sx in 0..samples_per_axis {
                    // Sub-pixel centers; with 1 sample this is the pixel center.
                    let s = (x as f32 + (sx as f32 + 0.5) / samples) / width as f32;
                    let t = (y as f32 + (sy as f32 + 0.5) / samples) / height as f32;

                    sum += trace(scene, &camera.ray(s, t)).clamp(Vec3::ZERO, Vec3::ONE);
                }
            }

            (sum / sample_count).powf(1.0 / GAMMA)
        })
        .collect()
}

/// Returns the linear (not gamma-encoded) color seen along a ray: the
/// shaded color of the closest hit, or the sky if the ray hits nothing.
fn trace(scene: &Scene, ray: &Ray) -> Vec3 {
    match scene.closest_hit(ray, T_MIN, f32::INFINITY) {
        Some(hit) => shade_pixel(ray, &hit, scene),
        None => scene.background(ray),
    }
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
}
