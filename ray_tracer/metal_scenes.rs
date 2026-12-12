//! Final project scenes: polished metal armor and blades.
//!
//! The metals are defined here once (`steel`, `bronze`, `gold`) so every
//! scene uses the same base reflectances `F0`.

use glam::Vec3;

use crate::light::PointLight;
use crate::material::Material;
use crate::plane::Plane;
use crate::scene::Scene;
use crate::sphere::Sphere;
use crate::transform::Transform;
use std::f32::consts::FRAC_PI_2;

/// Polished steel: nearly neutral, slightly cool `F0`.
pub fn steel(roughness: f32) -> Material {
    Material::metal(Vec3::new(0.60, 0.61, 0.63), roughness)
}

/// Bronze: orange-brown `F0`.
pub fn bronze(roughness: f32) -> Material {
    Material::metal(Vec3::new(0.80, 0.50, 0.26), roughness)
}

/// Gold: strong red and green, weak blue.
pub fn gold(roughness: f32) -> Material {
    Material::metal(Vec3::new(1.00, 0.71, 0.29), roughness)
}

/// The studio: a dark, faintly reflective floor, a back wall, two bright
/// softboxes and a dim sky gradient. Polished metal needs contrast to look
/// polished, so the surroundings are mostly dark with a few bright shapes.
pub fn studio() -> Scene {
    let mut scene = Scene::new();

    scene.set_ambient(Vec3::splat(0.04));
    scene.set_sky(Vec3::new(0.60, 0.58, 0.58), Vec3::new(0.10, 0.16, 0.34));
    scene.add_light(PointLight::new(
        Vec3::new(-5.0, 9.0, 5.0),
        Vec3::new(1.0, 0.95, 0.85),
    ));
    scene.add_light(PointLight::new(
        Vec3::new(6.0, 5.0, 4.0),
        Vec3::new(0.30, 0.36, 0.50),
    ));

    // Floor.
    scene.add_shape(Plane::horizontal(
        0.0,
        Material::new(Vec3::new(0.16, 0.16, 0.18), Vec3::ZERO, 1.0)
            .with_reflection(Vec3::splat(0.05), 0.04),
    ));

    // Back wall: a vertical plane (the plane's +Y turned toward +Z).
    scene.add_shape(Plane::new(
        Transform::new(Vec3::new(0.0, 0.0, -9.0), Vec3::new(FRAC_PI_2, 0.0, 0.0), Vec3::ONE),
        Material::lambert(Vec3::new(0.07, 0.08, 0.10)),
    ));

    // Softboxes: bright emissive spheres that show up as crisp highlights in
    // polished metal and as soft glows in worn metal.
    scene.add_shape(Sphere::with_radius(
        1.6,
        Vec3::new(-10.0, 5.0, 3.0),
        Material::emissive(Vec3::splat(6.0)),
    ));
    scene.add_shape(Sphere::with_radius(
        1.2,
        Vec3::new(10.0, 4.0, 2.0),
        Material::emissive(Vec3::new(4.0, 4.6, 6.0)),
    ));

    scene
}

/// Check-in scene: three metal spheres (steel, bronze, gold) with different
/// roughness, and a few colored matte spheres behind them to reflect.
pub fn three_metal_spheres() -> Scene {
    let mut scene = studio();
    let r = 1.0;

    scene.add_shape(Sphere::with_radius(r, Vec3::new(-2.6, r, 0.0), steel(0.0)));
    scene.add_shape(Sphere::with_radius(r, Vec3::new(0.0, r, -0.8), bronze(0.08)));
    scene.add_shape(Sphere::with_radius(r, Vec3::new(2.6, r, 0.0), gold(0.30)));

    let matte = |c: Vec3| Material::lambert(c);
    for (x, z, color) in [
        (-4.5, -4.0, Vec3::new(0.8, 0.15, 0.15)),
        (-1.5, -5.0, Vec3::new(0.15, 0.6, 0.25)),
        (1.8, -4.6, Vec3::new(0.2, 0.3, 0.85)),
        (4.6, -3.8, Vec3::new(0.9, 0.8, 0.2)),
    ] {
        scene.add_shape(Sphere::with_radius(0.9, Vec3::new(x, 0.9, z), matte(color)));
    }

    scene
}
