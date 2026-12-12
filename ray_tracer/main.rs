//! Entry point: builds demo scenes and renders each to `renders/*.png`.
//!
//! ```text
//! cargo run --release              # Earth + starfield, and the grid test (Stage 4, the default)
//! cargo run --release -- earth     # just the Earth + starfield
//! cargo run --release -- meshes    # mesh demos (Stage 3)
//! cargo run --release -- spheres   # the four-sphere images from Stage 2
//! cargo run --release -- all       # everything
//! cargo run --release -- metals    # final project: metal check-in + hero images (SPP=256 for final quality)
//! cargo run --release -- metals bug      # acne bug image
//! cargo run --release -- metals measure  # noise vs samples
//! cargo run --release -- meshes scene_left   # only images whose name contains "scene_left"
//! ```
//!
//! # Program overview (read the files in this order)
//!
//! 1. `ray.rs`, `camera.rs`: a camera turns a pixel into a `Ray`.
//! 2. `transform.rs`: each shape's translate/rotate/scale, plus its inverse.
//! 3. `shape.rs`: the `Shape` trait and `HitRecord` (what a hit reports).
//! 4. `sphere.rs`, `plane.rs`: simple analytic shapes.
//! 5. `polymesh.rs`: indexed triangle mesh, triangle hit test, normal
//!    interpolation.
//! 6. `obj.rs`: reads `.obj` files (vertices, normals, triangles) into a
//!    `PolyMesh`.
//! 7. `material.rs`, `light.rs`: surface colors and point lights, and the
//!    Blinn-Phong `shade_pixel` function (including hard shadows).
//! 8. `scene.rs`: stores shapes and lights; finds the closest hit.
//! 9. `render.rs`: loops over pixels, traces rays, writes to the `Film`.
//! 10. `film.rs`: the pixel buffer, saved as a PNG.
//! 11. `texture.rs`: an image looked up by `(u, v)`; `sphere.rs` converts a
//!     hit point to `(u, v)`; `material.rs` uses the texture color as the
//!     diffuse color.
//! 12. `earth_scenes.rs`, `mesh_scenes.rs`, `sphere_scenes.rs`: the demo
//!     scenes rendered here.
//!
//! # Per-pixel flow
//!
//! ```text
//! camera.ray(s, t) -> scene.closest_hit(ray) -> shade_pixel(ray, hit, scene)
//!                        |                         |-> shadow ray per light
//!                        |                         `-> Blinn-Phong sum
//!                        `-> each shape's hit(); a PolyMesh calls hit() on
//!                            every triangle and interpolates the normal
//! ```

mod armor_scenes;
mod bvh;
mod camera;
mod earth_scenes;
mod film;
mod light;
mod material;
mod metal_scenes;
mod mesh_scenes;
mod obj;
mod plane;
mod polymesh;
mod ray;
mod reflection;
mod render;
mod revolve;
mod rng;
mod scene;
mod shape;
mod sphere;
mod sphere_scenes;
mod texture;
mod transform;

use std::error::Error;
use std::fs;
use std::time::Instant;

use camera::Camera;
use glam::Vec3;
use mesh_scenes::Demo;
use render::{render_scene, render_with, ReflectionMode, RenderOptions, Sampling};

const WIDTH: u32 = 1024;
const HEIGHT: u32 = 768;
const ASPECT: f32 = WIDTH as f32 / HEIGHT as f32;

/// Sub-pixel samples per axis (3 x 3 = 9 rays per pixel) for smooth edges.
const SAMPLES_PER_AXIS: u32 = 3;

/// The vase / table / backdrop scene (objects named Backdrop, Table, Vase).
/// Replace this file with your own Blender export.
const SCENE_PATH: &str = "assets/scene.obj";

/// The Earth map (NASA Blue Marble, 1024 x 512) for the texture-mapping demo.
const EARTH_PATH: &str = "assets/earth-map.jpg";

/// Any triangle `.obj` with vertices and normals (e.g. a public-domain model).
const MODEL_PATH: &str = "assets/model.obj";

/// Renders one demo and saves it under `renders/`.
fn render_demo(demo: &Demo) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    let film = render_scene(&demo.camera, &demo.scene, WIDTH, HEIGHT, SAMPLES_PER_AXIS);
    let path = format!("renders/{}", demo.file);

    film.save_png(&path)?;
    println!("Saved {path} ({:.1}s)", start.elapsed().as_secs_f32());

    Ok(())
}

/// Stage 2: four spheres on a ground plane, four lighting setups.
fn sphere_demos() -> Vec<Demo> {
    // The camera sits above and in front of the spheres, looking down at
    // them so the ground plane fills the background.
    let camera = || {
        Camera::new(
            Vec3::new(0.0, 5.0, 9.0),
            Vec3::new(0.0, 0.3, -2.0),
            ASPECT,
            40.0_f32.to_radians(),
        )
    };

    vec![
        Demo {
            file: "lambert.png".into(),
            scene: sphere_scenes::lambert_scene(),
            camera: camera(),
        },
        Demo {
            file: "blinn_phong.png".into(),
            scene: sphere_scenes::blinn_phong_scene(),
            camera: camera(),
        },
        Demo {
            file: "dramatic.png".into(),
            scene: sphere_scenes::dramatic_scene(),
            camera: camera(),
        },
        Demo {
            file: "shininess.png".into(),
            scene: sphere_scenes::shininess_scene(),
            camera: camera(),
        },
    ]
}

/// Stage 3: hardcoded meshes, an `.obj` model, and the vase/table/backdrop
/// scene. A missing or unreadable `.obj` is reported and skipped.
fn mesh_demos() -> Vec<Demo> {
    let mut demos = vec![
        mesh_scenes::pyramid_demo(ASPECT),
        mesh_scenes::smooth_demo(ASPECT),
    ];

    match mesh_scenes::model_demo(MODEL_PATH, ASPECT) {
        Ok(demo) => demos.push(demo),
        Err(error) => eprintln!("Skipping {MODEL_PATH}: {error}"),
    }

    match mesh_scenes::room_demos(SCENE_PATH, ASPECT) {
        Ok(room) => demos.extend(room),
        Err(error) => eprintln!("Skipping {SCENE_PATH}: {error}"),
    }

    demos
}

/// Stage 4: the Earth map on a sphere against a starfield, plus a test grid on
/// the same sphere for checking the mapping. A missing or unreadable texture
/// is reported and skipped.
fn earth_demos() -> Vec<Demo> {
    let mut demos = Vec::new();

    match earth_scenes::earth_demo(EARTH_PATH, ASPECT) {
        Ok(demo) => demos.push(demo),
        Err(error) => eprintln!("Skipping {EARTH_PATH}: {error}"),
    }

    demos.push(earth_scenes::grid_demo(ASPECT));

    demos
}

/// Final project: metal scenes. `spp` jittered samples per pixel (glossy
/// reflection needs many), at the usual 1024 x 768.
fn render_metal(file: &str, scene: &scene::Scene, camera: &Camera, options: &RenderOptions) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    let film = render_with(camera, scene, WIDTH, HEIGHT, options);
    let path = format!("renders/{file}");

    film.save_png(&path)?;
    println!("Saved {path} ({:.1}s)", start.elapsed().as_secs_f32());

    Ok(())
}

/// Bug image: the same hero scene with the epsilon fix removed (`t_min = 0`,
/// no reflection offset), which shows self-intersection "acne". The fixed
/// image is `hero_metal.png`.
fn bug_demo(camera: &Camera, scene: &scene::Scene, spp: u32) -> Result<(), Box<dyn Error>> {
    let mut options = RenderOptions::new(Sampling::Jittered(spp), ReflectionMode::Fresnel);

    options.t_min = 0.0;
    options.reflection_bias = 0.0;
    render_metal("hero_bug_acne.png", scene, camera, &options)
}

/// Noise measurement: RMS error of an `n`-sample render against a
/// high-sample reference of the same scene, camera and resolution. The
/// reference uses different random numbers (`seed`) than the test renders.
fn measure(camera: &Camera, scene: &scene::Scene, triangles: usize) -> Result<(), Box<dyn Error>> {
    let (w, h) = (512u32, 384u32);
    let ref_spp: u32 = std::env::var("REF_SPP").ok().and_then(|v| v.parse().ok()).unwrap_or(1024);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let render_at = |spp: u32, seed: u32| {
        let mut o = RenderOptions::new(Sampling::Jittered(spp), ReflectionMode::Fresnel);
        o.seed = seed;
        let start = Instant::now();
        let film = render_with(camera, scene, w, h, &o);
        (film, start.elapsed().as_secs_f32())
    };

    let (reference, ref_time) = render_at(ref_spp, 7_000_000);
    reference.save_png("renders/measure_reference.png")?;
    println!("reference: {ref_spp} spp, {ref_time:.1}s");

    let mut csv = String::from("spp,rmse,seconds\n");
    for spp in [1u32, 4, 16, 64, 256] {
        let (film, secs) = render_at(spp, 0);
        let mut sum = 0.0f64;

        for y in 0..h {
            for x in 0..w {
                let d = film.get_pixel(x, y) - reference.get_pixel(x, y);
                sum += (d.x * d.x + d.y * d.y + d.z * d.z) as f64 / 3.0;
            }
        }

        let rmse = (sum / (w * h) as f64).sqrt();
        println!("{spp:>4} spp  rmse {rmse:.4}  {secs:.1}s");
        csv += &format!("{spp},{rmse:.5},{secs:.2}\n");
    }

    csv += &format!("# resolution {w}x{h}, reference {ref_spp} spp, triangles {triangles}, threads {threads}\n");
    fs::write("renders/measure.csv", csv)?;

    Ok(())
}

fn metal_demos(filter: Option<&str>) -> Result<(), Box<dyn Error>> {
    let camera = Camera::new(
        Vec3::new(0.0, 3.2, 9.5),
        Vec3::new(0.0, 0.9, -1.0),
        ASPECT,
        38.0_f32.to_radians(),
    );
    let scene = metal_scenes::three_metal_spheres();
    let spp = std::env::var("SPP").ok().and_then(|v| v.parse().ok()).unwrap_or(64);

    let hero_camera = Camera::new(
        Vec3::new(0.0, 2.4, 9.0),
        Vec3::new(-0.1, 1.2, -0.3),
        ASPECT,
        40.0_f32.to_radians(),
    );
    let (hero, hero_triangles) = armor_scenes::hero_scene();

    if filter == Some("bug") {
        return bug_demo(&hero_camera, &hero, spp);
    }
    if filter == Some("measure") {
        return measure(&hero_camera, &hero, hero_triangles);
    }

    for (file, mode) in [
        ("hero_mirror.png", ReflectionMode::Mirror),
        ("hero_metal.png", ReflectionMode::Fresnel),
    ] {
        if filter.is_none_or(|f| file.contains(f)) {
            render_metal(file, &hero, &hero_camera, &RenderOptions::new(Sampling::Jittered(spp), mode))?;
        }
    }

    for (file, mode) in [
        ("checkin_mirror.png", ReflectionMode::Mirror),
        ("checkin_metal.png", ReflectionMode::Fresnel),
    ] {
        if filter.is_none_or(|f| file.contains(f)) {
            render_metal(file, &scene, &camera, &RenderOptions::new(Sampling::Jittered(spp), mode))?;
        }
    }

    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "earth".into());

    if mode == "metals" {
        fs::create_dir_all("renders")?;
        return metal_demos(std::env::args().nth(2).as_deref());
    }

    let demos = match mode.as_str() {
        "earth" => earth_demos(),
        "spheres" => sphere_demos(),
        "meshes" => mesh_demos(),
        "all" => {
            let mut all = sphere_demos();
            all.extend(mesh_demos());
            all.extend(earth_demos());
            all
        }
        other => {
            eprintln!("Unknown mode '{other}'. Use: earth, spheres, meshes or all.");
            std::process::exit(2);
        }
    };

    // Optional second argument: only render images whose file name contains it.
    let filter = std::env::args().nth(2);

    fs::create_dir_all("renders")?;

    for demo in demos
        .iter()
        .filter(|d| filter.as_ref().is_none_or(|f| d.file.contains(f.as_str())))
    {
        render_demo(demo)?;
    }

    Ok(())
}
