//! The Stage 2 demo scenes: four spheres on a ground plane in four lighting
//! setups (Lambert, Blinn-Phong, dramatic, and a shininess sweep).

use glam::Vec3;

use crate::light::PointLight;
use crate::material::Material;
use crate::plane::Plane;
use crate::scene::Scene;
use crate::sphere::Sphere;

const SPHERE_RADIUS: f32 = 1.0;

/// Centers of the four spheres. They rest on the ground plane `y = 0` and
/// are staggered in depth so their shadows and reflections stay readable.
fn sphere_centers() -> [Vec3; 4] {
    [
        Vec3::new(-3.3, SPHERE_RADIUS, -1.0),
        Vec3::new(-1.1, SPHERE_RADIUS, -2.4),
        Vec3::new(1.1, SPHERE_RADIUS, -2.4),
        Vec3::new(3.3, SPHERE_RADIUS, -1.0),
    ]
}

/// Builds a scene of four spheres (one material each) on a ground plane.
fn four_spheres(ground: Material, materials: [Material; 4]) -> Scene {
    let mut scene = Scene::new();

    scene.add_shape(Plane::horizontal(0.0, ground));

    for (center, material) in sphere_centers().into_iter().zip(materials) {
        scene.add_shape(Sphere::with_radius(SPHERE_RADIUS, center, material));
    }

    scene
}

fn matte(r: f32, g: f32, b: f32) -> Material {
    Material::lambert(Vec3::new(r, g, b))
}

fn glossy(diffuse: Vec3, specular: Vec3, shininess: f32) -> Material {
    Material::new(diffuse, specular, shininess)
}

/// Image 1: Lambert shading only (no specular), warm key light plus cool fill.
pub fn lambert_scene() -> Scene {
    let mut scene = four_spheres(
        matte(0.72, 0.72, 0.70),
        [
            matte(0.85, 0.15, 0.15),
            matte(0.15, 0.65, 0.25),
            matte(0.20, 0.30, 0.85),
            matte(0.90, 0.75, 0.15),
        ],
    );

    scene.set_ambient(Vec3::splat(0.07));
    scene.set_sky(Vec3::new(0.75, 0.82, 0.92), Vec3::new(0.25, 0.42, 0.72));
    scene.add_light(PointLight::new(
        Vec3::new(-6.0, 9.0, 4.0),
        Vec3::new(0.95, 0.88, 0.78),
    ));
    scene.add_light(PointLight::new(
        Vec3::new(7.0, 5.0, 3.0),
        Vec3::new(0.22, 0.28, 0.42),
    ));

    scene
}

/// Image 2: Blinn-Phong with a mix of glossy and semi-glossy materials.
pub fn blinn_phong_scene() -> Scene {
    let mut scene = four_spheres(
        glossy(Vec3::new(0.35, 0.36, 0.40), Vec3::splat(0.25), 30.0),
        [
            glossy(Vec3::new(0.80, 0.10, 0.12), Vec3::splat(0.90), 90.0),
            glossy(Vec3::new(0.10, 0.55, 0.35), Vec3::splat(0.55), 35.0),
            glossy(Vec3::new(0.15, 0.25, 0.80), Vec3::splat(1.00), 200.0),
            glossy(Vec3::new(0.75, 0.55, 0.15), Vec3::new(1.0, 0.85, 0.50), 55.0),
        ],
    );

    scene.set_ambient(Vec3::splat(0.06));
    scene.set_sky(Vec3::new(0.62, 0.66, 0.74), Vec3::new(0.12, 0.16, 0.32));
    scene.add_light(PointLight::new(
        Vec3::new(-5.0, 8.0, 5.0),
        Vec3::new(0.90, 0.88, 0.85),
    ));
    scene.add_light(PointLight::new(
        Vec3::new(6.0, 6.0, 4.0),
        Vec3::new(0.45, 0.50, 0.65),
    ));

    scene
}

/// Image 3: dramatic low warm light with long shadows plus a teal back light.
pub fn dramatic_scene() -> Scene {
    let mut scene = four_spheres(
        glossy(Vec3::new(0.22, 0.20, 0.24), Vec3::splat(0.35), 60.0),
        [
            glossy(Vec3::new(0.85, 0.85, 0.80), Vec3::splat(0.80), 120.0),
            glossy(Vec3::new(0.72, 0.38, 0.20), Vec3::new(0.95, 0.60, 0.35), 40.0),
            glossy(Vec3::new(0.35, 0.15, 0.55), Vec3::splat(0.70), 80.0),
            glossy(Vec3::new(0.30, 0.75, 0.60), Vec3::splat(0.50), 25.0),
        ],
    );

    scene.set_ambient(Vec3::new(0.04, 0.05, 0.08));
    scene.set_sky(Vec3::new(0.35, 0.22, 0.20), Vec3::new(0.03, 0.04, 0.10));
    scene.add_light(PointLight::new(
        Vec3::new(-7.0, 3.5, 4.0),
        Vec3::new(1.00, 0.72, 0.42),
    ));
    scene.add_light(PointLight::new(
        Vec3::new(4.0, 5.0, -9.0),
        Vec3::new(0.15, 0.55, 0.60),
    ));

    scene
}

/// Image 4: identical red spheres whose shininess increases left to right.
pub fn shininess_scene() -> Scene {
    let red = Vec3::new(0.70, 0.08, 0.10);
    let white = Vec3::splat(0.90);

    let mut scene = four_spheres(
        matte(0.55, 0.55, 0.58),
        [
            glossy(red, white, 4.0),
            glossy(red, white, 20.0),
            glossy(red, white, 80.0),
            glossy(red, white, 400.0),
        ],
    );

    scene.set_ambient(Vec3::splat(0.06));
    scene.set_sky(Vec3::new(0.70, 0.74, 0.80), Vec3::new(0.20, 0.28, 0.45));
    scene.add_light(PointLight::new(
        Vec3::new(-4.0, 8.0, 6.0),
        Vec3::new(0.95, 0.95, 0.95),
    ));
    scene.add_light(PointLight::new(
        Vec3::new(6.0, 5.0, 5.0),
        Vec3::new(0.30, 0.32, 0.38),
    ));

    scene
}

