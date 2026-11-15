//! The PolyMesh demo scenes:
//!
//! 1. `pyramid_demo`: a hardcoded pyramid (hard edges, flat normals).
//! 2. `smooth_demo`: a hardcoded icosphere drawn twice, flat vs. smooth
//!    normals, to show normal interpolation across connected triangles.
//! 3. `model_demo`: any `.obj` file read by `obj.rs`, auto-fitted to the view.
//! 4. `room_demos`: the vase / table / backdrop scene from `assets/scene.obj`
//!    seen from three camera angles.

use std::collections::HashMap;

use glam::Vec3;

use crate::camera::Camera;
use crate::light::PointLight;
use crate::material::Material;
use crate::obj::{ObjError, ObjModel};
use crate::plane::Plane;
use crate::polymesh::PolyMesh;
use crate::scene::Scene;
use crate::transform::Transform;

/// One image to render: a file name, a scene and a camera.
pub struct Demo {
    pub file: String,
    pub scene: Scene,
    pub camera: Camera,
}

fn fov() -> f32 {
    40.0_f32.to_radians()
}

/// A square-based pyramid with its base on `y = 0`, flat shaded.
///
/// Five vertices and six triangles. Each triangle has its own normal, so the
/// apex (one vertex) carries four different normals.
pub fn pyramid(half_width: f32, height: f32, transform: Transform, material: Material) -> PolyMesh {
    let w = half_width;
    let vertices = vec![
        Vec3::new(-w, 0.0, -w),
        Vec3::new(w, 0.0, -w),
        Vec3::new(w, 0.0, w),
        Vec3::new(-w, 0.0, w),
        Vec3::new(0.0, height, 0.0),
    ];
    let faces = [
        // Four sides, counter-clockwise seen from outside.
        [0, 1, 4],
        [1, 2, 4],
        [2, 3, 4],
        [3, 0, 4],
        // Square base (two triangles) facing down.
        [0, 2, 1],
        [0, 3, 2],
    ];

    PolyMesh::with_flat_normals(vertices, &faces, transform, material)
}

/// The 12 vertices and 20 triangles of an icosahedron (unit sphere).
fn icosahedron() -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let t = (1.0 + 5.0_f32.sqrt()) / 2.0;
    let vertices = [
        (-1.0, t, 0.0),
        (1.0, t, 0.0),
        (-1.0, -t, 0.0),
        (1.0, -t, 0.0),
        (0.0, -1.0, t),
        (0.0, 1.0, t),
        (0.0, -1.0, -t),
        (0.0, 1.0, -t),
        (t, 0.0, -1.0),
        (t, 0.0, 1.0),
        (-t, 0.0, -1.0),
        (-t, 0.0, 1.0),
    ]
    .map(|(x, y, z)| Vec3::new(x, y, z).normalize())
    .to_vec();

    let faces = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];

    (vertices, faces)
}

/// Splits every triangle into four by adding edge midpoints pushed out to
/// the unit sphere. One round turns 20 triangles into 80.
fn subdivide(vertices: &mut Vec<Vec3>, faces: &[[usize; 3]]) -> Vec<[usize; 3]> {
    let mut midpoints: HashMap<(usize, usize), usize> = HashMap::new();
    let mut midpoint = |a: usize, b: usize, vertices: &mut Vec<Vec3>| -> usize {
        let key = (a.min(b), a.max(b));

        *midpoints.entry(key).or_insert_with(|| {
            vertices.push(((vertices[a] + vertices[b]) * 0.5).normalize());
            vertices.len() - 1
        })
    };

    let mut result = Vec::with_capacity(faces.len() * 4);

    for &[a, b, c] in faces {
        let ab = midpoint(a, b, vertices);
        let bc = midpoint(b, c, vertices);
        let ca = midpoint(c, a, vertices);

        result.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
    }

    result
}

/// A unit icosphere with 80 triangles. `smooth` chooses per-vertex normals
/// (looks round) or per-face normals (looks like a faceted gem).
pub fn icosphere(smooth: bool, transform: Transform, material: Material) -> PolyMesh {
    let (mut vertices, faces) = icosahedron();
    let faces = subdivide(&mut vertices, &faces);

    if smooth {
        PolyMesh::with_smooth_normals(vertices, &faces, transform, material)
    } else {
        PolyMesh::with_flat_normals(vertices, &faces, transform, material)
    }
}

fn matte(r: f32, g: f32, b: f32) -> Material {
    Material::lambert(Vec3::new(r, g, b))
}

fn ground() -> Plane {
    Plane::horizontal(
        0.0,
        Material::new(Vec3::new(0.62, 0.62, 0.60), Vec3::splat(0.12), 20.0),
    )
}

/// Hard edges: a pyramid, turned so three faces face the camera.
pub fn pyramid_demo(aspect: f32) -> Demo {
    let material = Material::new(Vec3::new(0.80, 0.55, 0.20), Vec3::splat(0.5), 40.0);
    let mut scene = Scene::new();

    scene.add_shape(ground());
    scene.add_shape(pyramid(
        1.4,
        2.4,
        Transform::new(Vec3::ZERO, Vec3::new(0.0, 0.6, 0.0), Vec3::ONE),
        material,
    ));
    scene.set_ambient(Vec3::splat(0.07));
    scene.set_sky(Vec3::new(0.65, 0.70, 0.78), Vec3::new(0.2, 0.3, 0.5));
    scene.add_light(PointLight::new(
        Vec3::new(-4.0, 6.0, 4.0),
        Vec3::new(0.90, 0.85, 0.75),
    ));
    scene.add_light(PointLight::new(
        Vec3::new(5.0, 3.0, 3.0),
        Vec3::new(0.30, 0.35, 0.50),
    ));

    Demo {
        file: "pyramid.png".into(),
        scene,
        camera: Camera::new(
            Vec3::new(3.5, 3.0, 6.0),
            Vec3::new(0.0, 0.9, 0.0),
            aspect,
            fov(),
        ),
    }
}

/// Smooth edges: the same 80-triangle sphere with flat normals (left) and
/// interpolated vertex normals (right).
pub fn smooth_demo(aspect: f32) -> Demo {
    let material = Material::new(Vec3::new(0.15, 0.40, 0.80), Vec3::splat(0.9), 80.0);
    let mut scene = Scene::new();

    scene.add_shape(ground());
    for (smooth, x) in [(false, -1.4), (true, 1.4)] {
        scene.add_shape(icosphere(
            smooth,
            Transform::new(Vec3::new(x, 1.0, 0.0), Vec3::ZERO, Vec3::ONE),
            material.clone(),
        ));
    }
    scene.set_ambient(Vec3::splat(0.07));
    scene.set_sky(Vec3::new(0.65, 0.70, 0.78), Vec3::new(0.2, 0.3, 0.5));
    scene.add_light(PointLight::new(
        Vec3::new(-4.0, 6.0, 5.0),
        Vec3::new(0.90, 0.85, 0.75),
    ));
    scene.add_light(PointLight::new(
        Vec3::new(5.0, 3.0, 4.0),
        Vec3::new(0.30, 0.35, 0.50),
    ));

    Demo {
        file: "smooth_vs_flat.png".into(),
        scene,
        camera: Camera::new(
            Vec3::new(0.0, 2.6, 6.5),
            Vec3::new(0.0, 0.9, 0.0),
            aspect,
            fov(),
        ),
    }
}

/// Scale and shift that make a mesh stand on `y = 0`, centered on the
/// origin, with the given height. Lets any `.obj` appear in a sensible place
/// whatever units it was modelled in.
fn fit_transform(bounds: (Vec3, Vec3), target_height: f32) -> Transform {
    let (min, max) = bounds;
    let center = (min + max) * 0.5;
    let scale = target_height / (max.y - min.y).max(1e-6);
    let translation = Vec3::new(-scale * center.x, -scale * min.y, -scale * center.z);

    Transform::new(translation, Vec3::ZERO, Vec3::splat(scale))
}

/// Loads any `.obj` file and renders it on a ground plane.
pub fn model_demo(path: &str, aspect: f32) -> Result<Demo, ObjError> {
    let model = ObjModel::load(path)?;
    let material = Material::new(Vec3::new(0.85, 0.62, 0.20), Vec3::new(1.0, 0.85, 0.5), 60.0);

    let mesh = model.mesh(Transform::identity(), material);
    let fit = fit_transform(mesh.bounds(), 2.4);
    let mesh = mesh.with_transform(fit);
    println!(
        "{path}: {} vertices, {} normals, {} triangles",
        mesh.vertices().len(),
        mesh.normals().len(),
        mesh.triangle_count()
    );

    let mut scene = Scene::new();
    scene.add_shape(ground());
    scene.add_shape(mesh);
    scene.set_ambient(Vec3::splat(0.07));
    scene.set_sky(Vec3::new(0.65, 0.70, 0.78), Vec3::new(0.2, 0.3, 0.5));
    scene.add_light(PointLight::new(
        Vec3::new(-4.0, 6.0, 5.0),
        Vec3::new(0.90, 0.85, 0.75),
    ));
    scene.add_light(PointLight::new(
        Vec3::new(5.0, 3.0, 4.0),
        Vec3::new(0.30, 0.35, 0.50),
    ));

    Ok(Demo {
        file: "model.png".into(),
        scene,
        camera: Camera::new(
            Vec3::new(2.5, 3.0, 6.5),
            Vec3::new(0.0, 1.2, 0.0),
            aspect,
            fov(),
        ),
    })
}

/// Builds the vase / table / backdrop scene from an `.obj` that contains
/// objects named `Backdrop`, `Table` and `Vase`, lit by three point lights.
fn room_scene(model: &ObjModel) -> Scene {
    let objects = [
        ("Backdrop", matte(0.60, 0.56, 0.50)),
        (
            "Table",
            Material::new(Vec3::new(0.42, 0.25, 0.13), Vec3::splat(0.22), 40.0),
        ),
        (
            "Vase",
            Material::new(Vec3::new(0.12, 0.28, 0.66), Vec3::splat(0.85), 120.0),
        ),
    ];

    let mut scene = Scene::new();

    for (name, material) in objects {
        match model.group_mesh(name, Transform::identity(), material) {
            Some(mesh) => {
                println!("  {name}: {} triangles", mesh.triangle_count());
                scene.add_shape(mesh);
            }
            None => eprintln!(
                "  warning: no object named '{name}' in the file (found: {:?})",
                model.group_names()
            ),
        }
    }

    scene.set_ambient(Vec3::splat(0.07));
    scene.set_sky(Vec3::new(0.3, 0.3, 0.33), Vec3::new(0.15, 0.15, 0.2));
    // Key (warm, front-left), fill (cool, front-right) and a back light that
    // adds a rim of light to the vase.
    scene.add_light(PointLight::new(
        Vec3::new(3.0, 0.0, 8.0),
        Vec3::new(0.62, 0.56, 0.46),
    ));
    scene.add_light(PointLight::new(
        Vec3::new(-4.0, -5.0, 4.8),
        Vec3::new(0.22, 0.27, 0.38),
    ));
    scene.add_light(PointLight::new(
        Vec3::new(4.0, 1.0, 6.0),
        Vec3::new(0.22, 0.19, 0.15),
    ));

    scene
}

/// The vase / table / backdrop scene from three camera angles.
pub fn room_demos(path: &str, aspect: f32) -> Result<Vec<Demo>, ObjError> {
    let model = ObjModel::load(path)?;
    println!(
        "{path}: objects {:?}, {} triangles",
        model.group_names(),
        model.triangle_count()
    );

    let target = Vec3::new(-1.1, 0.73, 0.8);
    let cameras = [
        ("scene_front.png", Vec3::new(4.5, 3.5, 6.2)),
        ("scene_left.png", Vec3::new(-3.2, 5.0, 6.7)),
        ("scene_right.png", Vec3::new(5.0, 5.0, -1.6)),
    ];

    Ok(cameras
        .into_iter()
        .map(|(file, eye)| Demo {
            file: file.into(),
            scene: room_scene(&model),
            camera: Camera::new(eye, target, aspect, fov()),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ray::Ray;
    use crate::shape::Shape;

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < 0.001,
            "Expected {expected}, but got {actual}"
        );
    }

    #[test]
    fn icosphere_has_80_outward_facing_triangles() {
        let mesh = icosphere(true, Transform::identity(), matte(1.0, 1.0, 1.0));

        assert_eq!(mesh.triangle_count(), 80);
        assert_eq!(mesh.vertices().len(), 42);

        for (i, triangle) in mesh.triangles().iter().enumerate() {
            let face_normal = triangle.geometric_normal(mesh.vertices());
            let center: Vec3 = mesh
                .triangle_vertices(i)
                .iter()
                .fold(Vec3::ZERO, |sum, &p| sum + p)
                / 3.0;
            assert!(face_normal.dot(center) > 0.0, "triangle {i} faces inward");
        }
    }

    #[test]
    fn smooth_icosphere_normals_point_away_from_the_center() {
        let mesh = icosphere(true, Transform::identity(), matte(1.0, 1.0, 1.0));

        for (&vertex, &normal) in mesh.vertices().iter().zip(mesh.normals()) {
            assert_vec3_approx(normal, vertex.normalize());
        }
    }

    #[test]
    fn flat_and_smooth_spheres_differ_only_in_the_normal_at_a_hit() {
        let flat = icosphere(false, Transform::identity(), matte(1.0, 1.0, 1.0));
        let smooth = icosphere(true, Transform::identity(), matte(1.0, 1.0, 1.0));
        let ray = Ray::new(Vec3::new(0.2, 0.3, 5.0), Vec3::NEG_Z);

        let flat_hit = flat.hit(&ray, 0.0, f32::INFINITY).unwrap();
        let smooth_hit = smooth.hit(&ray, 0.0, f32::INFINITY).unwrap();

        assert_vec3_approx(flat_hit.point, smooth_hit.point);
        // The smooth normal tracks the true sphere normal at the hit point
        // far better than the flat face normal does.
        let true_normal = smooth_hit.point.normalize();
        assert!(smooth_hit.normal.dot(true_normal) > flat_hit.normal.dot(true_normal));
    }

    #[test]
    fn fit_transform_stands_the_mesh_on_the_ground_at_the_origin() {
        let bounds = (Vec3::new(10.0, 4.0, -6.0), Vec3::new(14.0, 12.0, -2.0));
        let transform = fit_transform(bounds, 2.0);

        let low_center = transform.point_to_world(Vec3::new(12.0, 4.0, -4.0));
        let high_center = transform.point_to_world(Vec3::new(12.0, 12.0, -4.0));

        assert_vec3_approx(low_center, Vec3::ZERO);
        assert_vec3_approx(high_center, Vec3::new(0.0, 2.0, 0.0));
    }

    #[test]
    fn pyramid_has_five_vertices_and_six_triangles() {
        let mesh = pyramid(1.0, 2.0, Transform::identity(), matte(1.0, 1.0, 1.0));

        assert_eq!(mesh.vertices().len(), 5);
        assert_eq!(mesh.triangle_count(), 6);
    }
}
