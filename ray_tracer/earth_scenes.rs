//! Stage 4 demo scenes: texture mapping on a sphere.
//!
//! * `earth_demo`: the NASA Earth map wrapped around a sphere, lit by one
//!   point light, against a starfield of a few hundred small bright spheres.
//! * `grid_demo`: the same sphere wearing a test grid, used to check that the
//!   mapping is right way up, not mirrored and not stretched.
//!
//! Where to look for the texture-mapping code:
//!
//! 1. `sphere.rs`, `sphere_uv`: hit point -> `(u, v)`.
//! 2. `texture.rs`, `Texture::sample`: `(u, v)` -> color from the image.
//! 3. `material.rs`, `shade_pixel`: that color becomes the diffuse color.

use std::sync::Arc;

use glam::Vec3;

use crate::camera::Camera;
use crate::light::PointLight;
use crate::material::Material;
use crate::mesh_scenes::Demo;
use crate::scene::Scene;
use crate::sphere::Sphere;
use crate::texture::Texture;
use crate::transform::Transform;

/// Radius of the Earth sphere. The camera is placed so it fills most of the
/// picture.
const EARTH_RADIUS: f32 = 1.6;

/// How many stars to scatter over the view.
const STAR_COUNT: usize = 450;

/// Turns the Earth about its vertical axis (radians). Negative values turn
/// the front of the globe toward the light; 0 puts longitude 0 (Africa) in
/// the middle of the picture.
const EARTH_SPIN: f32 = -0.50;

/// Tilts the Earth's axis sideways (radians), like the real 23.4 degrees.
const EARTH_TILT: f32 = 0.41;

/// Nods the north pole toward the camera (radians), so more of the northern
/// hemisphere (Europe, the Mediterranean) is visible.
const EARTH_NOD: f32 = 0.28;

fn fov() -> f32 {
    35.0_f32.to_radians()
}

/// The camera shared by the Earth scenes: close enough that the globe fills
/// most of the frame.
fn camera(aspect: f32) -> Camera {
    Camera::new(Vec3::new(0.0, 0.0, 6.6), Vec3::ZERO, aspect, fov())
}

/// A small, fast pseudo-random number generator, so the starfield is the same
/// on every run (and tests can rely on it).
struct Rng(u64);

impl Rng {
    /// A number in `0.0..1.0`.
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);

        // The top 24 bits fit exactly in an f32.
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A number in `low..high`.
    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }
}

/// Adds `count` small glowing spheres far behind the Earth.
///
/// Each star is placed along a random ray through the picture, so the stars
/// spread evenly over the image, and a random distance, size, brightness and
/// slight tint. Stars that would fall behind the Earth are skipped (they
/// would be hidden anyway). Stars use an emissive material so they shine
/// regardless of the light.
fn add_starfield(scene: &mut Scene, camera: &Camera, count: usize, seed: u64) {
    let mut rng = Rng(seed);

    // Half the angle the Earth covers as seen from the camera, plus a margin.
    let to_earth = (Vec3::ZERO - camera.eye()).normalize();
    let earth_angle = (EARTH_RADIUS / camera.eye().length()).asin() + 0.02;

    let mut placed = 0;

    while placed < count {
        let direction = camera.ray(rng.next(), rng.next()).direction();

        if direction.dot(to_earth).clamp(-1.0, 1.0).acos() < earth_angle {
            continue;
        }

        let distance = rng.range(60.0, 90.0);
        let radius = rng.range(0.04, 0.14);

        // Most stars are dim; a few are brilliant.
        let brightness = 0.3 + 0.7 * rng.next().powi(3);
        let tint = match (rng.next() * 3.0) as u32 {
            0 => Vec3::new(1.0, 0.86, 0.72), // warm
            1 => Vec3::new(0.76, 0.86, 1.0), // cool
            _ => Vec3::ONE,                  // white
        };

        scene.add_shape(Sphere::with_radius(
            radius,
            camera.eye() + direction * distance,
            Material::emissive(tint * brightness),
        ));
        placed += 1;
    }
}

/// The Earth, lit by one point light, against a starfield.
///
/// `texture_path` is the Earth map (`assets/earth-map.jpg`).
pub fn earth_demo(texture_path: &str, aspect: f32) -> image::ImageResult<Demo> {
    let texture = Arc::new(Texture::load(texture_path)?);
    println!(
        "{texture_path}: {}x{} texture",
        texture.width(),
        texture.height()
    );

    let camera = camera(aspect);
    let mut scene = Scene::new();

    // The picture supplies the color, so the base color is white. A little
    // specular gives the oceans a soft highlight; the shininess is low so it
    // is broad rather than a hard dot.
    scene.add_shape(Sphere::new(
        Transform::new(
            Vec3::ZERO,
            Vec3::new(EARTH_NOD, EARTH_SPIN, EARTH_TILT),
            Vec3::splat(EARTH_RADIUS),
        ),
        Material::textured(texture, Vec3::splat(0.14), 45.0),
    ));

    add_starfield(&mut scene, &camera, STAR_COUNT, 20261115);
    println!("{} shapes in the scene", scene.shape_count());

    // One light, up and to the left, so the right edge falls into shadow.
    scene.add_light(PointLight::new(
        Vec3::new(-10.0, 3.0, 2.5),
        Vec3::splat(1.3),
    ));
    // Just enough ambient light to see the night side faintly.
    scene.set_ambient(Vec3::splat(0.022));
    // Black sky: the stars are the only thing behind the globe.
    scene.set_sky(Vec3::ZERO, Vec3::ZERO);

    Ok(Demo {
        file: "earth.png".into(),
        scene,
        camera,
    })
}

/// A sphere wearing the test grid, to check the mapping's orientation.
///
/// Seen from +Z with the north pole nodded toward you, you should see: the
/// black "north" cap at the top, red increasing to the right (east), green
/// increasing upward (north), and grid squares of the same shape along the
/// equator.
pub fn grid_demo(aspect: f32) -> Demo {
    let texture = Arc::new(Texture::test_grid(1024, 512));
    let mut scene = Scene::new();

    // Nod the north pole toward the camera so the black "north" cap shows.
    scene.add_shape(Sphere::new(
        Transform::new(
            Vec3::ZERO,
            Vec3::new(0.6, 0.0, 0.0),
            Vec3::splat(EARTH_RADIUS),
        ),
        Material::textured(texture, Vec3::splat(0.1), 20.0),
    ));
    scene.add_light(PointLight::new(
        Vec3::new(-6.0, 6.0, 10.0),
        Vec3::splat(0.9),
    ));
    scene.set_ambient(Vec3::splat(0.25));
    scene.set_sky(Vec3::splat(0.08), Vec3::splat(0.08));

    Demo {
        file: "grid_test.png".into(),
        scene,
        camera: camera(aspect),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ray::Ray;
    use crate::shape::Shape;

    fn stars_for_test() -> (Scene, Camera) {
        let camera = camera(4.0 / 3.0);
        let mut scene = Scene::new();

        add_starfield(&mut scene, &camera, 300, 7);

        (scene, camera)
    }

    #[test]
    fn the_starfield_has_the_requested_number_of_stars() {
        let (scene, _) = stars_for_test();

        assert_eq!(scene.shape_count(), 300);
    }

    #[test]
    fn stars_glow_and_are_small_and_far_away() {
        let (scene, camera) = stars_for_test();

        // Look along a ray through each star: it must hit an emissive,
        // unlit-looking sphere well behind the Earth.
        let mut seen = 0;
        for i in 0..40 {
            for j in 0..30 {
                let ray = camera.ray((i as f32 + 0.5) / 40.0, (j as f32 + 0.5) / 30.0);
                if let Some(hit) = scene.closest_hit(&ray, 1e-4, f32::INFINITY) {
                    assert!(hit.material.emission.length() > 0.2);
                    assert_eq!(hit.material.diffuse, Vec3::ZERO);
                    assert!(hit.t > 55.0, "star too close: t = {}", hit.t);
                    seen += 1;
                }
            }
        }
        assert!(seen > 0, "no star was hit by a coarse grid of rays");
    }

    #[test]
    fn no_star_sits_in_front_of_or_inside_the_earth_disc() {
        let (scene, camera) = stars_for_test();
        let earth = Sphere::with_radius(EARTH_RADIUS, Vec3::ZERO, Material::lambert(Vec3::ONE));

        // A ray aimed at the Earth's center region must reach the Earth, not
        // a star, so nothing blocks the globe.
        for (s, t) in [(0.5, 0.5), (0.45, 0.55), (0.55, 0.45)] {
            let ray: Ray = camera.ray(s, t);
            let globe = earth.hit(&ray, 1e-4, f32::INFINITY).unwrap().t;
            let nearest = scene
                .closest_hit(&ray, 1e-4, f32::INFINITY)
                .map(|hit| hit.t)
                .unwrap_or(f32::INFINITY);

            assert!(nearest > globe, "a star is in front of the Earth");
        }
    }

    #[test]
    fn the_starfield_is_the_same_every_time() {
        let (a, camera) = stars_for_test();
        let (b, _) = stars_for_test();

        for i in 0..50 {
            let ray = camera.ray((i as f32 + 0.5) / 50.0, 0.37);
            let ta = a.closest_hit(&ray, 1e-4, f32::INFINITY).map(|h| h.t);
            let tb = b.closest_hit(&ray, 1e-4, f32::INFINITY).map(|h| h.t);

            assert_eq!(ta, tb);
        }
    }

    #[test]
    fn rng_stays_in_range() {
        let mut rng = Rng(1);

        for _ in 0..1000 {
            let x = rng.range(2.0, 5.0);
            assert!((2.0..5.0).contains(&x));
        }
    }

    #[test]
    fn the_grid_demo_builds_a_textured_globe() {
        let demo = grid_demo(4.0 / 3.0);
        let ray = demo.camera.ray(0.5, 0.5);
        let hit = demo.scene.closest_hit(&ray, 1e-4, f32::INFINITY).unwrap();

        assert!(hit.material.texture.is_some());
        let (u, v) = hit.uv.unwrap();

        // Longitude 0 faces the camera. The pole is nodded toward it by 0.6
        // radians, so the point in the middle of the picture is 0.6 radians
        // (about 34 degrees) north of the equator.
        assert!((u - 0.5).abs() < 0.01, "u = {u}");
        assert!(
            (v - (0.5 + 0.6 / std::f32::consts::PI)).abs() < 0.01,
            "v = {v}"
        );
    }
}
