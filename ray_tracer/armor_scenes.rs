//! The final-project pieces: a knight's helmet, a round shield with a
//! raised boss, and a longsword, plus the hero scene that puts them on the
//! studio floor.
//!
//! * Helmet, shield, grip, guard and pommel are surfaces of revolution
//!   (`revolve.rs`).
//! * The blade is a hand-built flat-faceted mesh with a diamond
//!   cross-section, so its edges are extremely thin triangles.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::Vec3;

use crate::material::Material;
use crate::metal_scenes::{bronze, gold, steel, studio};
use crate::polymesh::PolyMesh;
use crate::revolve::{capsule_profile, revolve, sphere_profile, tube_profile};
use crate::scene::Scene;
use crate::transform::Transform;

/// Segments around the axis for the large pieces.
const SEGMENTS: usize = 64;

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Helmet profile `(r, y)`: a gently bulging cylinder (neck opening at
/// `y = 0`) capped by an elliptical dome whose top is a pole at `y = 1.5`.
pub fn helmet_profile() -> Vec<(f32, f32)> {
    let mut profile = Vec::new();

    // Lower body, 0 <= y <= 0.9: radius grows from 0.50 to 0.55 with zero
    // slope at the top so it joins the dome smoothly.
    for k in 0..=12 {
        let y = 0.9 * k as f32 / 12.0;
        profile.push((0.50 + 0.05 * smoothstep(y / 0.5), y));
    }
    // Dome: quarter ellipse, from the rim to the pole.
    for k in 1..=14 {
        let a = FRAC_PI_2 * k as f32 / 14.0;
        profile.push(((0.55 * a.cos()).max(0.0), 0.9 + 0.6 * a.sin()));
    }

    profile
}

/// The helmet: a steel shell with an eye slit and a gold rim band. The
/// front faces +Z; `transform` places it.
pub fn helmet(transform: &Transform, shell: Material, band: Material) -> Vec<PolyMesh> {
    // Cut the eye slit: skip triangles in a band at the front.
    let slit = |c: Vec3| c.z > 0.1 && c.x.abs() < 0.36 && c.y > 0.80 && c.y < 0.90;

    vec![
        revolve(&helmet_profile(), SEGMENTS, false, transform.clone(), shell, Some(&slit)),
        revolve(
            &tube_profile(0.505, 0.01, 0.045, 12),
            SEGMENTS,
            true,
            transform.clone(),
            band,
            None,
        ),
    ]
}

/// Height of the shield's dished face at radius `r` (radius 1.5).
fn shield_face_y(r: f32) -> f32 {
    0.12 * (1.0 - (r / 1.5) * (r / 1.5))
}

/// Round shield, face toward +Y: steel face, bronze rim tube, gold boss.
pub fn shield(transform: &Transform, face: Material, rim: Material, boss: Material) -> Vec<PolyMesh> {
    // Face, from the rim in to the boss.
    let face_profile: Vec<(f32, f32)> = (0..=24)
        .map(|k| {
            let r = 1.5 - (1.5 - 0.30) * k as f32 / 24.0;
            (r, shield_face_y(r))
        })
        .collect();

    // Boss: a dome from its base ring up to the pole.
    let base = shield_face_y(0.30);
    let boss_profile: Vec<(f32, f32)> = (0..=10)
        .map(|k| {
            let a = FRAC_PI_2 * (1.0 - k as f32 / 10.0);
            (0.30 * a.sin(), base + 0.28 * a.cos())
        })
        .collect();

    vec![
        revolve(&face_profile, SEGMENTS, false, transform.clone(), face, None),
        revolve(&tube_profile(1.5, 0.0, 0.07, 14), SEGMENTS, true, transform.clone(), rim, None),
        revolve(&boss_profile, SEGMENTS, false, transform.clone(), boss, None),
    ]
}

/// Blade with a diamond cross-section: a point at `y = 0`, full width by
/// `y = taper`, ending flat at `y = length`.
pub fn blade(length: f32, taper: f32, half_width: f32, half_thick: f32, transform: Transform, material: Material) -> PolyMesh {
    let ring = |y: f32| {
        [
            Vec3::new(0.0, y, -half_width),
            Vec3::new(half_thick, y, 0.0),
            Vec3::new(0.0, y, half_width),
            Vec3::new(-half_thick, y, 0.0),
        ]
    };

    let mut vertices = vec![Vec3::ZERO];
    vertices.extend(ring(taper));
    vertices.extend(ring(length));

    let mut faces = Vec::new();

    for k in 0..4 {
        faces.push([0, 1 + k, 1 + (k + 1) % 4]);
    }
    for k in 0..4 {
        let (a, b) = (1 + k, 1 + (k + 1) % 4);
        let (c, d) = (5 + (k + 1) % 4, 5 + k);
        faces.push([a, b, c]);
        faces.push([a, c, d]);
    }
    faces.push([5, 6, 7]);
    faces.push([5, 7, 8]);

    PolyMesh::with_flat_normals(vertices, &faces, transform, material)
}

/// A longsword with its tip at `tip`, standing up, turned by `yaw` about its
/// own axis and leaning by `lean` radians about Z. The blade is wide along its
/// local Z and thin along X, as is the crossguard.
pub fn sword(tip: Vec3, yaw: f32, lean: f32, blade_m: Material, guard_m: Material, grip_m: Material, pommel_m: Material) -> Vec<PolyMesh> {
    let (s, c) = lean.sin_cos();
    // Local point (x, y) on the sword -> world, rotated about the tip.
    let place = |x: f32, y: f32| tip + Vec3::new(c * x - s * y, s * x + c * y, 0.0);

    let blade_len = 3.0;
    let guard_y = blade_len;
    let grip_len = 0.5;

    vec![
        blade(
            blade_len,
            0.6,
            0.17,
            0.045,
            Transform::new(tip, Vec3::new(0.0, yaw, lean), Vec3::ONE),
            blade_m,
        ),
        // Crossguard: a capsule lying along the sword's local X.
        revolve(
            &capsule_profile(0.055, 0.55, 6),
            24,
            false,
            Transform::new(place(0.0, guard_y), Vec3::new(FRAC_PI_2, yaw, lean), Vec3::ONE),
            guard_m,
            None,
        ),
        // Grip.
        revolve(
            &capsule_profile(0.035, grip_len / 2.0 - 0.035, 4),
            24,
            false,
            Transform::new(place(0.0, guard_y + 0.05 + grip_len / 2.0), Vec3::new(0.0, yaw, lean), Vec3::ONE),
            grip_m,
            None,
        ),
        // Pommel.
        revolve(
            &sphere_profile(0.09, 10),
            32,
            false,
            Transform::new(place(0.0, guard_y + 0.05 + grip_len + 0.07), Vec3::new(0.0, yaw, lean), Vec3::ONE),
            pommel_m,
            None,
        ),
    ]
}

/// Hero scene: shield leaning at the back left, helmet at the center, sword
/// planted on the right, all on the studio floor.
pub fn hero_scene() -> (Scene, usize) {
    let mut triangles = 0;
    let mut scene = studio();

    // Shield tilted back 20 degrees from vertical: rotating about X by
    // 70 degrees turns its face normal (+Y) to point up 20 degrees above
    // horizontal toward the camera. The bottom of the rim just touches y = 0.
    let tilt = 80.0_f32.to_radians();
    let lift = 1.5 * (10.0_f32.to_radians()).cos() + 0.07;
    let shield_t = Transform::new(Vec3::new(-2.6, lift, -1.2), Vec3::new(tilt, 0.45, 0.0), Vec3::ONE);

    for mesh in shield(&shield_t, steel(0.18), bronze(0.06), gold(0.04)) {
        triangles += mesh.triangle_count();
        scene.add_shape(mesh);
    }

    let helmet_t = Transform::new(Vec3::new(0.1, 0.0, 1.0), Vec3::new(0.0, 0.5, 0.0), Vec3::splat(1.1));

    for mesh in helmet(&helmet_t, steel(0.02), gold(0.03)) {
        triangles += mesh.triangle_count();
        scene.add_shape(mesh);
    }

    for mesh in sword(
        Vec3::new(2.3, -0.02, 0.2),
        0.6,
        -0.10,
        steel(0.0),
        bronze(0.05),
        bronze(0.28),
        gold(0.05),
    ) {
        triangles += mesh.triangle_count();
        scene.add_shape(mesh);
    }

    let _ = PI;
    (scene, triangles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ray::Ray;
    use crate::shape::Shape;

    #[test]
    fn helmet_profile_runs_bottom_to_a_pole() {
        let p = helmet_profile();

        assert_eq!(p[0], (0.50, 0.0));
        assert!(p.last().unwrap().0.abs() < 1e-6);
        assert!((p.last().unwrap().1 - 1.5).abs() < 1e-5);
    }

    #[test]
    fn eye_slit_removes_triangles() {
        let t = Transform::identity();
        let whole = revolve(&helmet_profile(), SEGMENTS, false, t.clone(), steel(0.0), None);
        let parts = helmet(&t, steel(0.0), gold(0.0));

        assert!(parts[0].triangle_count() < whole.triangle_count());
    }

    #[test]
    fn blade_has_ten_triangles_and_a_sharp_tip() {
        let b = blade(2.3, 0.5, 0.13, 0.04, Transform::identity(), steel(0.0));

        assert_eq!(b.triangle_count(), 4 + 8 + 2);
        // A ray along -X at mid-blade hits the diamond's ridge.
        let ray = Ray::new(Vec3::new(3.0, 1.0, 0.0), Vec3::NEG_X);
        let hit = b.hit(&ray, 0.0, f32::INFINITY).expect("hit the blade");
        assert!((hit.t - (3.0 - 0.04)).abs() < 1e-3);
    }

    #[test]
    fn a_ray_along_the_thin_edge_direction_still_hits_the_flat_face() {
        let b = blade(2.3, 0.5, 0.13, 0.04, Transform::identity(), steel(0.0));
        // z = 0.12 is inside the half-width 0.13, very near the thin edge.
        let ray = Ray::new(Vec3::new(1.0, 1.0, 0.12), Vec3::NEG_X);

        assert!(b.hit(&ray, 0.0, f32::INFINITY).is_some());
        // Just outside the edge misses.
        let miss = Ray::new(Vec3::new(1.0, 1.0, 0.14), Vec3::NEG_X);
        assert!(b.hit(&miss, 0.0, f32::INFINITY).is_none());
    }

    #[test]
    fn hero_scene_has_all_the_pieces() {
        // helmet 2 + shield 3 + sword 4 + floor 1
        assert_eq!(hero_scene().0.shape_count(), 13);
    }
}
